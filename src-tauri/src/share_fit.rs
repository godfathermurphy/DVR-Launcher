use crate::auto_tune::{self as tune, Facts, Tier};
use crate::share_settings::{Group, Line};
use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Level {
    No,
    Heavy,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Reason {
    Rtx,
    FrameGeneration,
    ManyFrames,
    Textures,
    Mode,
    Resolution,
    Screen,
    Hdr,
    Console,
    Budget,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct Fit {
    pub id: String,
    pub level: Level,
    pub why: Reason,
}

fn sides(value: &str) -> Option<(u32, u32)> {
    let (w, h) = match value {
        "P1440" => return Some((2560, 1440)),
        "P2160" => return Some((3840, 2160)),
        _ => value.split_once('x')?,
    };
    Some((w.trim().parse().ok()?, h.trim().parse().ok()?))
}

fn frames(value: &str) -> u32 {
    value
        .strip_suffix('x')
        .and_then(|n| n.parse().ok())
        .unwrap_or(0)
}

fn check(
    key: &str,
    value: &str,
    f: &Facts,
    hdr: Option<bool>,
    after: &dyn Fn(&str) -> String,
) -> Option<(Level, Reason)> {
    let tier = tune::tier(f.vram_gb);
    let small = tier.is_some_and(|t| t <= Tier::Gb8);
    let refused = |key: &str| {
        !tune::dlss_guard(f, &|k| if k == key { "dlss" } else { "" }.to_owned(), false).is_empty()
    };
    let rtx = matches!(tune::family(f), tune::Family::Rtx(_));
    let known = f.vendor.is_some();
    match key {
        "upscaler" if value == "dlss" && refused("upscaler") => Some((Level::No, Reason::Rtx)),
        "frame_generator" if value == "dlss" && refused("frame_generator") => {
            Some((Level::No, Reason::FrameGeneration))
        }
        "ray_reconstruction" | "dlss_rr" | "neural_rendering" if value == "on" && known && !rtx => {
            Some((Level::No, Reason::Rtx))
        }
        "frame_generation" | "frame_gen" => {
            let times = frames(value);
            if times < 2 {
                None
            } else if known
                && after("frame_generator") == "dlss"
                && times > tune::generation_most(f)
            {
                Some((Level::No, Reason::FrameGeneration))
            } else if times >= 3 && small {
                Some((Level::Heavy, Reason::ManyFrames))
            } else {
                None
            }
        }
        "texture_detail" => {
            let down = match value {
                "1 level down" => 1,
                "2 levels down" => 2,
                _ => 0,
            };
            let wanted = match tier? {
                Tier::Small | Tier::Gb6 => 2,
                Tier::Gb8 => 1,
                _ => 0,
            };
            (down < wanted).then_some((Level::Heavy, Reason::Textures))
        }
        "upscaler_mode" => (small && matches!(value, "native" | "ultra quality" | "quality"))
            .then_some((Level::Heavy, Reason::Mode)),
        "upscaler_scale" => (small && value.parse::<f64>().is_ok_and(|s| s > 0.6))
            .then_some((Level::Heavy, Reason::Mode)),
        "resolution" | "output" => {
            let (w, h) = sides(value)?;
            if f.display.is_some_and(|(sw, sh)| w > sw || h > sh) {
                Some((Level::Heavy, Reason::Screen))
            } else {
                (small && h >= 1440).then_some((Level::Heavy, Reason::Resolution))
            }
        }
        "hdr" => (value == "on" && hdr == Some(false)).then_some((Level::No, Reason::Hdr)),
        "console" => (value == "series-x" && tune::series_s(f) == Some(true))
            .then_some((Level::Heavy, Reason::Console)),
        "card_budget" => value
            .parse::<f64>()
            .is_ok_and(|mb| f.vram_gb > 0.0 && mb > f.vram_gb * 1024.0 * 1.03)
            .then_some((Level::Heavy, Reason::Budget)),
        _ => None,
    }
}

pub(crate) fn fits(
    lines: &[Line],
    f: &Facts,
    hdr: Option<bool>,
    now: &dyn Fn(&str) -> String,
) -> Vec<Fit> {
    let after = |key: &str| {
        lines
            .iter()
            .find(|l| l.key == key && matches!(l.group, Group::Game | Group::Own))
            .map_or_else(|| now(key), |l| l.to.clone())
    };
    lines
        .iter()
        .filter(|l| matches!(l.group, Group::Game | Group::Own | Group::Dvr))
        .filter_map(|l| {
            let (level, why) = check(&l.key, &l.to, f, hdr, &after)?;
            Some(Fit {
                id: l.id.clone(),
                level,
                why,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::Vendor;

    fn line(group: Group, key: &str, to: &str) -> Line {
        Line {
            id: format!("{}.{key}", group.name()),
            group,
            key: key.into(),
            from: "default".into(),
            to: to.into(),
        }
    }

    fn pc(vendor: Vendor, gpu: &str, vram_gb: f64) -> Facts {
        Facts {
            vendor: Some(vendor),
            gpu: gpu.into(),
            vram_gb,
            display: Some((1920, 1080)),
            ..Facts::default()
        }
    }

    fn told(lines: &[Line], f: &Facts, hdr: Option<bool>) -> Vec<(String, Level, Reason)> {
        fits(lines, f, hdr, &|_| "default".into())
            .into_iter()
            .map(|x| (x.id, x.level, x.why))
            .collect()
    }

    fn a_big_setup() -> Vec<Line> {
        vec![
            line(Group::Dvr, "console", "series-x"),
            line(Group::Own, "card_budget", "16384"),
            line(Group::Game, "upscaler", "dlss"),
            line(Group::Game, "upscaler_mode", "native"),
            line(Group::Game, "frame_generator", "dlss"),
            line(Group::Game, "frame_generation", "4x"),
            line(Group::Game, "texture_detail", "full"),
            line(Group::Game, "resolution", "3840x2160"),
            line(Group::Game, "hdr", "on"),
            line(Group::Game, "ray_reconstruction", "on"),
            line(Group::Game, "gamma", "30"),
            line(Group::Look, "look", "vivid"),
        ]
    }

    #[test]
    fn a_big_cards_setup_is_too_much_for_a_small_one() {
        let small = pc(Vendor::Nvidia, "NVIDIA GeForce RTX 4060", 8.0);
        let ids = told(&a_big_setup(), &small, Some(false));
        assert_eq!(
            ids,
            [
                ("dvr.console", Level::Heavy, Reason::Console),
                ("own.card_budget", Level::Heavy, Reason::Budget),
                ("game.upscaler_mode", Level::Heavy, Reason::Mode),
                ("game.frame_generation", Level::No, Reason::FrameGeneration),
                ("game.texture_detail", Level::Heavy, Reason::Textures),
                ("game.resolution", Level::Heavy, Reason::Screen),
                ("game.hdr", Level::No, Reason::Hdr),
            ]
            .map(|(id, level, why)| (id.to_owned(), level, why))
        );
        let mut big = pc(Vendor::Nvidia, "NVIDIA GeForce RTX 5090", 32.0);
        big.display = Some((3840, 2160));
        assert!(told(&a_big_setup(), &big, Some(true)).is_empty());
    }

    #[test]
    fn dlss_does_not_run_on_a_radeon_and_an_unknown_card_is_not_judged() {
        let radeon = pc(Vendor::Amd, "AMD Radeon RX 7900 XTX", 24.0);
        let ids: Vec<String> = told(&a_big_setup(), &radeon, None)
            .into_iter()
            .filter(|x| x.1 == Level::No)
            .map(|x| x.0)
            .collect();
        assert_eq!(
            ids,
            [
                "game.upscaler",
                "game.frame_generator",
                "game.frame_generation",
                "game.ray_reconstruction"
            ]
        );
        let fsr = [
            line(Group::Game, "frame_generator", "fsr"),
            line(Group::Game, "frame_generation", "2x"),
        ];
        assert!(told(&fsr, &radeon, None).is_empty());
        assert!(told(&a_big_setup(), &Facts::default(), None).is_empty());
    }
}
