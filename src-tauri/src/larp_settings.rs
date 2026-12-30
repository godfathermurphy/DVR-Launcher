use serde::Serialize;
use std::path::Path;

pub(crate) const FILE: &str = "7952987A/settings.ini";

pub(crate) const DEFAULT: &str = "default";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Section {
    Picture,
    Untested,
}

impl Section {
    fn header(self) -> &'static str {
        match self {
            Section::Picture => "[picture]",
            Section::Untested => "[untested]",
        }
    }
}

pub(crate) struct Setting {
    pub key: &'static str,
    pub section: Section,
    pub choices: &'static [&'static str],
}

const SWITCH: &[&str] = &["off", "on"];
const QUALITY: &[&str] = &["low", "medium", "high", "ultra"];
const DISTANCE: &[&str] = &["0.25", "0.5", "0.75", "1", "1.5", "2", "4"];
const CROWD: &[&str] = &[
    "0%", "10%", "25%", "40%", "50%", "65%", "75%", "85%", "100%", "125%", "150%",
];
const DRAW: &[&str] = &[
    "20%", "30%", "40%", "50%", "60%", "70%", "80%", "90%", "100%", "125%", "150%",
];

const fn picture(key: &'static str, choices: &'static [&'static str]) -> Setting {
    Setting {
        key,
        section: Section::Picture,
        choices,
    }
}

const fn untested(key: &'static str, choices: &'static [&'static str]) -> Setting {
    Setting {
        key,
        section: Section::Untested,
        choices,
    }
}

pub(crate) const SETTINGS: &[Setting] = &[
    picture(
        "resolution",
        &[
            "3840x2160",
            "5120x1440",
            "3440x1440",
            "2560x1440",
            "1920x1080",
            "1664x936",
            "1280x720",
        ],
    ),
    picture("frame_rate", &["30", "40", "60"]),
    picture("draw_scale", DRAW),
    picture("crowd_density", CROWD),
    picture("traffic_density", CROWD),
    picture("full_reflections", SWITCH),
    picture("texture_sharpness", &["sharp", "soft", "off"]),
    picture("depth_of_field", SWITCH),
    picture("antilag2", SWITCH),
    picture("upscaler", &["off", "dlss", "fsr", "dittosr"]),
    picture(
        "upscaler_mode",
        &[
            "native",
            "ultra quality",
            "quality",
            "balanced",
            "performance",
            "ultra performance",
        ],
    ),
    picture(
        "upscaler_sharpening",
        &[
            "off", "0.1", "0.2", "0.3", "0.4", "0.5", "0.6", "0.7", "0.8", "0.9", "1",
        ],
    ),
    picture("hud_placement", &["centered", "screen edges"]),
    picture("hud_scale", &["50%", "75%", "100%", "125%", "150%"]),
    picture(
        "exposure",
        &[
            "-2.0", "-1.5", "-1.0", "-0.75", "-0.5", "-0.25", "0.0", "+0.25", "+0.5", "+0.75",
            "+1.0", "+1.5", "+2.0",
        ],
    ),
    picture("frame_generation", &["off", "2x", "3x", "4x", "5x", "6x"]),
    picture("frame_generator", &["dlss", "fsr", "mvfg", "ditto"]),
    picture("reflex", &["off", "on", "boost"]),
    picture("texture_detail", &["full", "1 level down", "2 levels down"]),
    picture("nvapi_cvv", SWITCH),
    picture("first_person", SWITCH),
    picture(
        "scaling_mode",
        &[
            "1/1", "1/2", "2/3", "3/4", "4/5", "5/6", "7/8", "9/10", "11/12", "14/15", "29/30",
        ],
    ),
    picture("taa", &["0", "1", "2"]),
    picture("motion_blur", SWITCH),
    picture("motion_blur_limit", &["4", "8", "12", "16", "24", "32"]),
    picture(
        "motion_blur_scale",
        &["0.25", "0.5", "0.75", "1", "1.5", "2"],
    ),
    picture(
        "gamma",
        &[
            "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15",
            "16", "17", "18", "19", "20", "21", "22", "23", "24", "25", "26", "27", "28", "29",
            "30",
        ],
    ),
    picture("upscaler_sharpener", &["rcas", "cas", "nis"]),
    picture("ray_reconstruction", SWITCH),
    picture("neural_rendering", SWITCH),
    picture("neural_rendering_scale", &["100%", "75%", "50%", "25%"]),
    picture("frame_warp", SWITCH),
    picture(
        "frame_warp_reach",
        &["1.0", "1.5", "1.9", "2.5", "3.0", "4.0"],
    ),
    picture(
        "first_person_fov",
        &[
            "70", "71", "72", "73", "74", "75", "76", "77", "78", "79", "80", "81", "82", "83",
            "84", "85", "86", "87", "88", "89", "90", "91", "92", "93", "94", "95", "96", "97",
            "98", "99", "100", "101", "102", "103", "104", "105", "106", "107", "108", "109",
            "110", "111", "112", "113", "114", "115", "116", "117", "118", "119", "120",
        ],
    ),
    picture("aim_vignette", SWITCH),
    picture("dark_edges", SWITCH),
    picture("heat_haze", SWITCH),
    picture("sync_interval", &["1", "2", "3", "4"]),
    picture("panel_scale", &["75%", "100%", "125%", "150%", "200%"]),
    untested("desired_fps", &["30", "40", "60"]),
    untested("directional_shadow_quality", QUALITY),
    untested("global_illumination_quality", QUALITY),
    untested("graphics_quality_preset", &["0", "1", "2", "3"]),
    untested("lighting_quality", QUALITY),
    untested("local_shadow_quality", QUALITY),
    untested("mirror_quality", QUALITY),
    untested("particle_quality", QUALITY),
    untested("reflection_quality", QUALITY),
    untested("subsurface_scatter_quality", QUALITY),
    untested("tessellation", QUALITY),
    untested("texture_quality", QUALITY),
    untested("volumetrics_quality", QUALITY),
    untested("water_quality", QUALITY),
    untested("async_compute_enabled", SWITCH),
    untested("alpha_transmission", QUALITY),
    untested("bvh_quality", QUALITY),
    untested("damage_models_enabled", SWITCH),
    untested("decal_quality", QUALITY),
    untested("decoration_texture_shift", &["0", "1", "2", "3"]),
    untested("deepsurface_quality", QUALITY),
    untested(
        "directional_screen_space_shadow_quality",
        &["0", "1", "2", "3"],
    ),
    untested("fur_display_quality", QUALITY),
    untested("grass_lod", DISTANCE),
    untested("hair_gpu_memory_budget", QUALITY),
    untested("hair_simulation_quality", QUALITY),
    untested("object_detail_distance", DISTANCE),
    untested("texture_distance_all", DISTANCE),
    untested(
        "texture_distance_high_mat",
        &["0.0625", "0.125", "0.1875", "0.25", "0.375", "0.5", "1"],
    ),
    untested(
        "texture_distance_medium_mat",
        &["0.125", "0.25", "0.375", "0.5", "0.75", "1", "2"],
    ),
    untested("texture_distance_low_mat", DISTANCE),
    untested("texture_distance_buildings", DISTANCE),
    untested("texture_distance_objects", DISTANCE),
    untested("texture_distance_hd_models", DISTANCE),
    untested("texture_distance_lone_hd", DISTANCE),
    untested(
        "texture_distance_distant",
        &["0.5", "1", "1.5", "2", "3", "4", "8"],
    ),
    untested(
        "texture_distance_far_1",
        &["1", "2", "3", "4", "6", "8", "16"],
    ),
    untested(
        "texture_distance_far_2",
        &["2", "4", "6", "8", "12", "16", "32"],
    ),
    untested(
        "texture_distance_far_3",
        &["4", "8", "12", "16", "24", "32", "64"],
    ),
    untested(
        "texture_distance_far_4",
        &["8", "16", "24", "32", "48", "64", "128"],
    ),
    untested("small_cull_threshold", &["0", "0.5", "1", "2", "4"]),
    untested(
        "texture_upgrades_a_frame",
        &["1", "2", "5", "10", "20", "40"],
    ),
    untested("texture_streaming_quality", QUALITY),
    untested(
        "lens_flares_screen_res_div_exponent",
        &["0", "1", "2", "3", "4"],
    ),
    untested("people_texture_limit", QUALITY),
    untested("people_props_texture_limit", QUALITY),
    untested("pom_quality", QUALITY),
    untested("rt_directional_shadows", QUALITY),
    untested("rt_local_shadows", QUALITY),
    untested("rt_lod_light_shadows", SWITCH),
    untested("rt_dynamic_shadows", SWITCH),
    untested("shadow_alpha_shadow_quality", QUALITY),
    untested("shadow_alpha_tinted_shadows", SWITCH),
    untested("shadow_grass_shadows", QUALITY),
    untested("shadow_long_shadows", SWITCH),
    untested("shadow_particle_shadows", SWITCH),
    untested("shadow_soft_shadows", QUALITY),
    untested(
        "sharpen_intensity",
        &["0", "0.25", "0.5", "0.75", "1", "1.25", "1.5", "2"],
    ),
    untested("ssro_sample_count", &["1", "2", "4", "8"]),
    untested("transfer_queues_enabled", SWITCH),
    untested("tree_quality", QUALITY),
    untested("tree_tessellation_enabled", SWITCH),
    untested("imposter_quality", QUALITY),
    untested("vehicle_lod_bias", &["-1", "-0.5", "0", "0.5", "1"]),
    untested("vehicle_texture_limit", QUALITY),
    untested("vehicle_hd_count", &["0", "1", "2", "3", "4", "6", "8"]),
    untested("volumetrics_lighting_quality", QUALITY),
    untested("volumetrics_raymarch_resolution_unclamped", SWITCH),
    untested("water_lighting_quality", QUALITY),
    untested("water_reflection_res_x", &["256", "512", "1024", "2048"]),
    untested("water_reflection_res_y", &["128", "256", "512", "1024"]),
    untested("water_reflection_ssr", SWITCH),
    untested("water_simulation_quality", QUALITY),
    untested("water_surface_wave_sim_quality", QUALITY),
    untested("water_tessellation_quality", QUALITY),
    untested("weapon_texture_limit", QUALITY),
    untested("world_height_shadow_quality", &["0", "1", "2", "3"]),
    untested("map_msaa", SWITCH),
    untested("vrs_enabled", SWITCH),
    untested("timecycle_quality", QUALITY),
    untested("texture_level_bias", &["-2", "-1", "-0.5", "0", "0.5", "1"]),
];

const RENAMED_KEYS: &[(&str, &str)] = &[
    ("lod_scale", "object_detail_distance"),
    ("tex_lod_scale_global", "texture_distance_all"),
    ("tex_lod_scale_mat_high", "texture_distance_high_mat"),
    ("tex_lod_scale_mat_med", "texture_distance_medium_mat"),
    ("tex_lod_scale_mat_low", "texture_distance_low_mat"),
    ("tex_lod_scale_buildings", "texture_distance_buildings"),
    ("tex_lod_scale_objects", "texture_distance_objects"),
    ("tex_lod_scale_hd", "texture_distance_hd_models"),
    ("tex_lod_scale_orphan_hd", "texture_distance_lone_hd"),
    ("tex_lod_scale_lod", "texture_distance_distant"),
    ("tex_lod_scale_slod1", "texture_distance_far_1"),
    ("tex_lod_scale_slod2", "texture_distance_far_2"),
    ("tex_lod_scale_slod3", "texture_distance_far_3"),
    ("tex_lod_scale_slod4", "texture_distance_far_4"),
    ("max_tex_upgrades_per_frame", "texture_upgrades_a_frame"),
    ("decoration_resolution_shift", "decoration_texture_shift"),
    ("manual_mip_bias", "texture_level_bias"),
    ("ped_max_texture_quality", "people_texture_limit"),
    ("ped_prop_max_texture_quality", "people_props_texture_limit"),
    ("vehicle_max_texture_quality", "vehicle_texture_limit"),
    ("weapon_max_texture_quality", "weapon_texture_limit"),
];

pub(crate) fn current_key(key: &str) -> &str {
    RENAMED_KEYS
        .iter()
        .find(|(old, _)| *old == key)
        .map_or(key, |(_, new)| new)
}

fn entry(line: &str) -> Option<(&str, &str)> {
    let t = line.trim_start_matches('\u{FEFF}').trim();
    if t.is_empty() || t.starts_with([';', '#', '[']) {
        return None;
    }
    let (key, value) = t.split_once('=')?;
    let value = value.split([';', '#']).next().unwrap_or("");
    Some((key.trim(), value.trim()))
}

fn inline_comment(line: &str) -> Option<&str> {
    let (_, value) = line.split_once('=')?;
    let at = value.find([';', '#'])?;
    Some(value[at..].trim_end())
}

fn lines(text: &str) -> Vec<&str> {
    text.split_inclusive('\n').collect()
}

fn old_name(key: &str) -> Option<&'static str> {
    RENAMED_KEYS
        .iter()
        .find(|(old, new)| *old == key || *new == key)
        .map(|(old, _)| *old)
}

pub(crate) fn old_spelling(text: &str) -> String {
    let rows = lines(text);
    let olds: Vec<Option<&str>> = rows
        .iter()
        .map(|l| entry(split_end(l).0).and_then(|(k, _)| old_name(k)))
        .collect();
    let mut out = String::with_capacity(text.len());
    for (i, line) in rows.iter().enumerate() {
        let Some(old) = olds[i] else {
            out.push_str(line);
            continue;
        };
        if olds[i + 1..].contains(&Some(old)) {
            continue;
        }
        let (body, end) = split_end(line);
        let key = entry(body).map_or(old, |(k, _)| k);
        match body.find(key) {
            Some(at) if key != old => {
                out.push_str(&body[..at]);
                out.push_str(old);
                out.push_str(&body[at + key.len()..]);
                out.push_str(end);
            }
            _ => out.push_str(line),
        }
    }
    out
}

pub(crate) fn read_by(
    exe: &Path,
    defs: Vec<crate::larp_schema::Def>,
) -> Vec<crate::larp_schema::Def> {
    let names: Vec<&str> = defs
        .iter()
        .flat_map(|d| [Some(d.key.as_str()), old_name(&d.key)])
        .flatten()
        .collect();
    let Some(found) = crate::launch_profile::program_says(exe, &names) else {
        return defs;
    };
    let knows = |key: &str| {
        names
            .iter()
            .zip(&found)
            .any(|(name, seen)| *seen && *name == key)
    };
    let kept: Vec<String> = defs
        .iter()
        .filter(|d| knows(&d.key) || old_name(&d.key).is_some_and(knows))
        .map(|d| d.key.clone())
        .collect();
    defs.into_iter().filter(|d| kept.contains(&d.key)).collect()
}

pub(crate) fn with_read_by(
    exe: &Path,
    mut defs: Vec<crate::larp_schema::Def>,
) -> Vec<crate::larp_schema::Def> {
    let extra: Vec<crate::larp_schema::Def> = {
        let have = |key: &str| {
            defs.iter()
                .any(|d| d.key == key || current_key(&d.key) == key)
        };
        read_by(exe, static_defs())
            .into_iter()
            .filter(|d| !have(&d.key) && old_name(&d.key).is_none_or(|old| !have(old)))
            .collect()
    };
    defs.extend(extra);
    defs
}

pub(crate) fn reads_old_names(exe: &Path) -> bool {
    type Seen =
        std::collections::HashMap<std::path::PathBuf, (u64, Option<std::time::SystemTime>, bool)>;
    static SEEN: std::sync::Mutex<Option<Seen>> = std::sync::Mutex::new(None);
    let Ok(meta) = std::fs::metadata(exe) else {
        return false;
    };
    let stamp = (meta.len(), meta.modified().ok());
    if let Some(&(len, modified, old)) = SEEN
        .lock()
        .unwrap()
        .get_or_insert_with(Default::default)
        .get(exe)
    {
        if (len, modified) == stamp {
            return old;
        }
    }
    let Ok(bytes) = std::fs::read(exe) else {
        return false;
    };
    let has = |needle: &[u8]| bytes.windows(needle.len()).any(|w| w == needle);
    let old = has(b"tex_lod_scale_global") && !has(b"texture_distance_all");
    SEEN.lock()
        .unwrap()
        .get_or_insert_with(Default::default)
        .insert(exe.to_path_buf(), (stamp.0, stamp.1, old));
    old
}

fn split_end(line: &str) -> (&str, &str) {
    let body = line.trim_end_matches(['\r', '\n']);
    (body, &line[body.len()..])
}

pub(crate) fn current(text: &str, key: &str) -> String {
    lines(text)
        .iter()
        .rev()
        .filter_map(|line| entry(split_end(line).0))
        .find(|(k, _)| current_key(k) == key)
        .map_or_else(|| DEFAULT.to_owned(), |(_, v)| v.to_owned())
}

pub(crate) fn has(text: &str, key: &str) -> bool {
    lines(text)
        .iter()
        .filter_map(|line| entry(split_end(line).0))
        .any(|(k, _)| current_key(k) == key)
}

pub(crate) fn without(text: &str, key: &str) -> String {
    let mut out = lines(text);
    if let Some(at) = out
        .iter()
        .rposition(|l| entry(split_end(l).0).is_some_and(|(k, _)| current_key(k) == key))
    {
        out.remove(at);
    }
    out.concat()
}

pub(crate) fn set(text: &str, key: &str, value: &str, section: Section) -> String {
    let mut out: Vec<String> = lines(text).into_iter().map(str::to_owned).collect();
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let fresh = format!("{key} = {value}");
    if let Some(i) = out
        .iter()
        .rposition(|l| entry(split_end(l).0).is_some_and(|(k, _)| current_key(k) == key))
    {
        let (body, end) = split_end(&out[i]);
        let bom = if body.starts_with('\u{FEFF}') {
            "\u{FEFF}"
        } else {
            ""
        };
        let written = entry(body).map_or(key, |(k, _)| k);
        let fresh = format!("{written} = {value}");
        let line = match inline_comment(body) {
            Some(comment) => format!("{bom}{fresh} {comment}{end}"),
            None => format!("{bom}{fresh}{end}"),
        };
        out[i] = line;
        return out.concat();
    }
    let ended = |out: &mut Vec<String>, i: usize| {
        if !out[i].ends_with('\n') {
            out[i].push_str(newline);
        }
    };
    let header = out.iter().position(|l| {
        split_end(l)
            .0
            .trim_start_matches('\u{FEFF}')
            .trim()
            .eq(section.header())
    });
    match header {
        Some(start) => {
            let end = out[start + 1..]
                .iter()
                .position(|l| split_end(l).0.trim().starts_with('['))
                .map_or(out.len(), |n| start + 1 + n);
            let after = (start + 1..end)
                .rev()
                .find(|&i| entry(split_end(&out[i]).0).is_some())
                .unwrap_or(start);
            ended(&mut out, after);
            out.insert(after + 1, format!("{fresh}{newline}"));
        }
        None => {
            if let Some(last) = out.len().checked_sub(1) {
                ended(&mut out, last);
                out.push(newline.to_owned());
            }
            out.push(format!("{}{newline}", section.header()));
            out.push(format!("{fresh}{newline}"));
        }
    }
    out.concat()
}

#[derive(Debug, Serialize)]
pub(crate) struct OptionView {
    pub key: String,
    pub section: Section,
    pub choices: Vec<String>,
    pub value: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub about: Option<String>,
    pub launch: bool,
}

#[derive(Debug, Serialize)]
pub(crate) struct View {
    pub exists: bool,
    pub running: bool,
    pub options: Vec<OptionView>,
    pub from_source: bool,
}

fn with_value(choices: &[String], value: &str) -> Vec<String> {
    let mut choices = choices.to_vec();
    let known = value.eq_ignore_ascii_case(DEFAULT)
        || choices.iter().any(|c| c.eq_ignore_ascii_case(value));
    if !known && !value.is_empty() {
        choices.push(value.to_owned());
    }
    choices
}

pub(crate) fn switch_value(switches: &str, env: &str) -> String {
    switches
        .lines()
        .rev()
        .filter_map(|line| line.trim().split_once('='))
        .find(|(name, _)| name.trim() == env)
        .map(|(_, value)| value.trim().to_owned())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| DEFAULT.to_owned())
}

pub(crate) fn with_switch(switches: &str, env: &str, value: &str) -> String {
    let mut lines: Vec<String> = switches
        .lines()
        .filter(|line| {
            line.trim()
                .split_once('=')
                .is_none_or(|(name, _)| name.trim() != env)
        })
        .map(str::to_owned)
        .collect();
    if value != DEFAULT {
        lines.push(format!("{env}={value}"));
    }
    lines.join("\n")
}

pub(crate) fn view_from(
    text: Option<&str>,
    running: bool,
    defs: &[crate::larp_schema::Def],
    switches: &str,
) -> View {
    let options = defs
        .iter()
        .map(|d| {
            let value = match (&d.env, d.launch_only) {
                (Some(env), true) => switch_value(switches, env),
                _ => text.map_or_else(|| DEFAULT.to_owned(), |text| current(text, &d.key)),
            };
            OptionView {
                key: d.key.clone(),
                section: if d.untested {
                    Section::Untested
                } else {
                    Section::Picture
                },
                choices: with_value(&d.choices, &value),
                value,
                label: Some(d.label.clone()).filter(|l| !l.is_empty()),
                about: Some(d.about.clone()).filter(|a| !a.is_empty()),
                launch: d.launch_only,
            }
        })
        .collect();
    View {
        exists: text.is_some(),
        running,
        options,
        from_source: true,
    }
}

pub(crate) fn change_from(
    text: &str,
    key: &str,
    value: &str,
    defs: &[crate::larp_schema::Def],
) -> Result<String, Refused> {
    let d = defs
        .iter()
        .find(|d| d.key == key && !d.launch_only)
        .ok_or(Refused::UnknownKey)?;
    let value = value.trim();
    let offered = value == DEFAULT || d.choices.iter().any(|c| c == value);
    if !offered && current(text, key) != value {
        return Err(Refused::UnknownValue);
    }
    let section = if d.untested {
        Section::Untested
    } else {
        Section::Picture
    };
    Ok(set(text, key, value, section))
}

pub(crate) fn static_defs() -> Vec<crate::larp_schema::Def> {
    SETTINGS
        .iter()
        .map(|s| crate::larp_schema::Def {
            key: s.key.to_owned(),
            untested: s.section == Section::Untested,
            label: String::new(),
            about: String::new(),
            choices: s.choices.iter().map(|c| (*c).to_owned()).collect(),
            env: None,
            launch_only: false,
        })
        .collect()
}

pub(crate) fn setting(key: &str) -> Option<&'static Setting> {
    SETTINGS.iter().find(|s| s.key == key)
}

pub(crate) fn view(text: Option<&str>, running: bool) -> View {
    let options = SETTINGS
        .iter()
        .map(|s| {
            let value = text.map_or_else(|| DEFAULT.to_owned(), |text| current(text, s.key));
            let choices: Vec<String> = s.choices.iter().map(|c| (*c).to_owned()).collect();
            OptionView {
                key: s.key.to_owned(),
                section: s.section,
                choices: with_value(&choices, &value),
                value,
                label: None,
                about: None,
                launch: false,
            }
        })
        .collect();
    View {
        exists: text.is_some(),
        running,
        options,
        from_source: false,
    }
}

pub(crate) fn view_for(text: Option<&str>, running: bool, exe: Option<&Path>) -> View {
    let mut view = view(text, running);
    if let Some(exe) = exe {
        let kept: Vec<String> = read_by(exe, static_defs())
            .into_iter()
            .map(|d| d.key)
            .collect();
        view.options.retain(|o| kept.contains(&o.key));
    }
    view
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Refused {
    UnknownKey,
    UnknownValue,
}

pub(crate) fn change(text: &str, key: &str, value: &str) -> Result<String, Refused> {
    let s = setting(key).ok_or(Refused::UnknownKey)?;
    let value = value.trim();
    let offered = value == DEFAULT || s.choices.contains(&value);
    if !offered && current(text, key) != value {
        return Err(Refused::UnknownValue);
    }
    Ok(set(text, key, value, s.section))
}

pub(crate) fn sixty_when_unset(text: &str, defs: &[crate::larp_schema::Def]) -> Option<String> {
    let offered = defs
        .iter()
        .any(|d| d.key == "frame_rate" && !d.launch_only && d.choices.iter().any(|c| c == "60"));
    if !offered || current(text, "frame_rate") != DEFAULT {
        return None;
    }
    change_from(text, "frame_rate", "60", defs).ok()
}

pub(crate) fn write(path: &Path, text: &str) -> std::io::Result<()> {
    let part = path.with_extension("ini.part");
    std::fs::write(&part, text)?;
    std::fs::rename(&part, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&part);
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE_TEXT: &str = "; The compatibility layer's settings for this title.\r\n\
;\r\n\
\r\n\
[picture]\r\n\
\r\n\
; Upscaler. What upscales the picture.\r\n\
upscaler = default\r\n\
upscaler_mode = quality ; mine\r\n\
reflex = on # boost stutters\r\n\
\r\n\
[untested]\r\n\
lod_scale = 2\r\n\
water_quality = default\r\n\
\r\n\
[layer]\r\n\
keep_graphics_pipelines = default\r\n";

    #[test]
    fn values_are_read_as_larp_reads_them() {
        assert_eq!(current(FILE_TEXT, "upscaler"), "default");
        assert_eq!(current(FILE_TEXT, "upscaler_mode"), "quality");
        assert_eq!(current(FILE_TEXT, "reflex"), "on");
        assert_eq!(current(FILE_TEXT, "object_detail_distance"), "2");
        assert_eq!(current(FILE_TEXT, "gamma"), "default");
        assert_eq!(current("\u{FEFF}taa = 1\ntaa = 2\n", "taa"), "2");
        assert_eq!(current("\u{FEFF}taa = 1\n", "taa"), "1");
    }

    #[test]
    fn a_change_rewrites_only_its_own_line() {
        let changed = change(FILE_TEXT, "upscaler", "dlss").unwrap();
        assert_eq!(
            changed,
            FILE_TEXT.replace("upscaler = default\r\n", "upscaler = dlss\r\n")
        );
        let changed = change(&changed, "reflex", "boost").unwrap();
        assert!(changed.contains("\r\nreflex = boost # boost stutters\r\n"));
        let changed = change(&changed, "upscaler_mode", "default").unwrap();
        assert!(changed.contains("\r\nupscaler_mode = default ; mine\r\n"));
        let changed = change(&changed, "object_detail_distance", "1").unwrap();
        assert!(changed.contains("\r\nlod_scale = 1\r\n"));
        assert!(!changed.contains("object_detail_distance"));
        let back = change(&changed, "upscaler", "default").unwrap();
        let back = change(&back, "reflex", "on").unwrap();
        let back = change(&back, "upscaler_mode", "quality").unwrap();
        let back = change(&back, "object_detail_distance", "2").unwrap();
        assert_eq!(back, FILE_TEXT);
    }

    #[test]
    fn a_missing_key_goes_after_its_sections_last_entry() {
        let changed = change(FILE_TEXT, "gamma", "15").unwrap();
        assert!(changed.contains("reflex = on # boost stutters\r\ngamma = 15\r\n\r\n[untested]"));
        let changed = change(&changed, "map_msaa", "on").unwrap();
        assert!(changed.contains("water_quality = default\r\nmap_msaa = on\r\n\r\n[layer]"));
        assert!(changed.ends_with("[layer]\r\nkeep_graphics_pipelines = default\r\n"));
        assert_eq!(current(&changed, "gamma"), "15");
    }

    #[test]
    fn a_missing_section_goes_at_the_end() {
        assert_eq!(
            change("; mine\nupscaler = fsr", "map_msaa", "off").unwrap(),
            "; mine\nupscaler = fsr\n\n[untested]\nmap_msaa = off\n"
        );
        assert_eq!(change("", "taa", "0").unwrap(), "[picture]\ntaa = 0\n");
        assert_eq!(
            change("[picture]\ntaa = 1", "gamma", "15").unwrap(),
            "[picture]\ntaa = 1\ngamma = 15\n"
        );
    }

    #[test]
    fn a_byte_order_mark_stays() {
        let changed = change("\u{FEFF}taa = 1\r\n", "taa", "2").unwrap();
        assert_eq!(changed, "\u{FEFF}taa = 2\r\n");
    }

    #[test]
    fn sixty_is_written_once_where_the_game_has_no_frame_rate_and_a_players_choice_stays() {
        let def = |key: &str, choices: &[&str]| crate::larp_schema::Def {
            key: key.into(),
            untested: false,
            label: String::new(),
            about: String::new(),
            choices: choices.iter().map(|c| (*c).to_string()).collect(),
            env: Some("LARP_FRAME_RATE".into()),
            launch_only: false,
        };
        let defs = vec![def("frame_rate", &["30", "40", "60"])];
        let fresh = sixty_when_unset("", &defs).unwrap();
        assert_eq!(current(&fresh, "frame_rate"), "60");
        let kept = "[picture]\r\nupscaler = dlss\r\n";
        let added = sixty_when_unset(kept, &defs).unwrap();
        assert_eq!(current(&added, "frame_rate"), "60");
        assert_eq!(current(&added, "upscaler"), "dlss");
        assert!(sixty_when_unset(&added, &defs).is_none());
        assert!(sixty_when_unset("frame_rate = 30\n", &defs).is_none());
        assert!(sixty_when_unset("", &[def("frame_rate", &["30", "40"])]).is_none());
        assert!(sixty_when_unset("", &[def("upscaler", &["dlss"])]).is_none());
    }

    #[test]
    fn a_port_installed_without_its_source_also_loses_the_30_cap() {
        let dir = std::env::temp_dir().join(format!("dvr-no-source-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("larp.exe");
        std::fs::write(&exe, b"MZ..frame_rate..crowd_density..upscaler..").unwrap();
        let defs = read_by(&exe, static_defs());
        let keys: Vec<&str> = defs.iter().map(|d| d.key.as_str()).collect();
        assert_eq!(keys, ["frame_rate", "crowd_density", "upscaler"]);
        let text = sixty_when_unset("", &defs).unwrap();
        assert_eq!(current(&text, "frame_rate"), "60");
        assert!(sixty_when_unset("[picture]\nframe_rate = 30\n", &defs).is_none());
        let fewer = change("", "crowd_density", "75%").unwrap();
        assert_eq!(current(&fewer, "crowd_density"), "75%");
        assert!(change("", "crowd_density", "74%").is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn only_larps_options_and_values_are_written() {
        assert_eq!(
            change(FILE_TEXT, "frame_rate", "61"),
            Err(Refused::UnknownValue)
        );
        assert_eq!(
            change(FILE_TEXT, "keep_graphics_pipelines", "on"),
            Err(Refused::UnknownKey)
        );
        assert_eq!(
            change(FILE_TEXT, "upscaler", "xess"),
            Err(Refused::UnknownValue)
        );
        let edited = change("[picture]\nresolution = 1440p\n", "resolution", "1440p").unwrap();
        assert_eq!(edited, "[picture]\nresolution = 1440p\n");
    }

    #[test]
    fn the_view_lists_every_option_and_a_hand_edited_value() {
        let missing = view(None, false);
        assert!(!missing.exists);
        assert!(missing.options.iter().all(|o| o.value == DEFAULT));
        let v = view(
            Some("[picture]\nresolution = 1440p\nupscaler = DLSS\n"),
            true,
        );
        assert!(v.exists && v.running);
        assert_eq!(v.options.len(), SETTINGS.len());
        let resolution = v.options.iter().find(|o| o.key == "resolution").unwrap();
        assert_eq!(resolution.value, "1440p");
        assert_eq!(resolution.choices.last().map(String::as_str), Some("1440p"));
        let upscaler = v.options.iter().find(|o| o.key == "upscaler").unwrap();
        assert_eq!(upscaler.choices.len(), 4);
    }

    #[test]
    fn every_option_is_larps_once_and_renamed_keys_lead_to_one() {
        for (i, s) in SETTINGS.iter().enumerate() {
            assert!(
                SETTINGS[i + 1..].iter().all(|other| other.key != s.key),
                "{} twice",
                s.key
            );
            assert!(!s.choices.is_empty() && !s.choices.contains(&DEFAULT));
        }
        for (old, new) in RENAMED_KEYS {
            assert!(setting(new).is_some(), "{new} is no option");
            assert!(setting(old).is_none(), "{old} is still an option");
        }
        assert!(SETTINGS.iter().any(|s| s.section == Section::Untested));
    }

    #[test]
    fn a_changed_setting_keeps_the_name_the_file_already_uses() {
        let text = "[untested]\ntex_lod_scale_global = 1 ; far\n";
        assert_eq!(
            change(text, "texture_distance_all", "0.75").unwrap(),
            "[untested]\ntex_lod_scale_global = 0.75 ; far\n"
        );
        assert_eq!(current(text, "texture_distance_all"), "1");
    }

    #[test]
    fn a_port_that_reads_only_the_old_names_gets_them() {
        let text = "[untested]\r\ntexture_distance_all = 0.75\r\nlod_scale = 1\r\ntaa = 1\r\nobject_detail_distance = 1.5\r\n";
        assert_eq!(
            old_spelling(text),
            "[untested]\r\ntex_lod_scale_global = 0.75\r\ntaa = 1\r\nlod_scale = 1.5\r\n"
        );
        let dir = std::env::temp_dir().join(format!("vil-old-names-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let only_old = dir.join("vodka.exe");
        std::fs::write(&only_old, b"MZ..tex_lod_scale_global..lod_scale..").unwrap();
        let both = dir.join("larp.exe");
        std::fs::write(&both, b"MZ..tex_lod_scale_global..texture_distance_all..").unwrap();
        let neither = dir.join("other.exe");
        std::fs::write(&neither, b"MZ....").unwrap();
        assert!(reads_old_names(&only_old));
        assert!(!reads_old_names(&both));
        assert!(!reads_old_names(&neither));
        assert!(!reads_old_names(&dir.join("missing.exe")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_settings_page_shows_only_what_the_ports_program_reads() {
        let dir = std::env::temp_dir().join(format!("vil-view-for-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("larp.exe");
        std::fs::write(
            &exe,
            b"MZ..upscalerframe_warpframe_warp_reachneural_renderingfirst_person_fovtex_lod_scale_global..",
        )
        .unwrap();
        let text = "[picture]\nframe_warp = on\n";
        let all = view(Some(text), false);
        let shown = view_for(Some(text), false, Some(&exe));
        let keys: Vec<&str> = shown.options.iter().map(|o| o.key.as_str()).collect();
        for key in [
            "upscaler",
            "frame_warp",
            "frame_warp_reach",
            "neural_rendering",
            "first_person_fov",
            "texture_distance_all",
        ] {
            assert!(keys.contains(&key), "{key}");
        }
        for key in ["heat_haze", "sync_interval", "ssro_sample_count"] {
            assert!(!keys.contains(&key), "{key}");
        }
        assert_eq!(
            shown
                .options
                .iter()
                .find(|o| o.key == "frame_warp")
                .map(|o| o.value.as_str()),
            Some("on")
        );
        assert!(shown.options.len() < all.options.len());
        let unreadable = view_for(Some(text), false, Some(&dir.join("missing.exe")));
        assert_eq!(unreadable.options.len(), all.options.len());
        assert_eq!(view_for(None, false, None).options.len(), all.options.len());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_older_source_gets_the_settings_its_newer_program_reads() {
        let dir = std::env::temp_dir().join(format!("vil-with-read-by-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("vodka.exe");
        std::fs::write(
            &exe,
            b"MZ..frame_warpframe_warp_reachneural_rendering_scaletex_lod_scale_globalupscaler..",
        )
        .unwrap();
        let source = |key: &str| crate::larp_schema::Def {
            key: key.to_owned(),
            untested: false,
            label: "From source".to_owned(),
            about: String::new(),
            choices: vec!["off".to_owned(), "on".to_owned()],
            env: None,
            launch_only: false,
        };
        let defs = with_read_by(
            &exe,
            vec![source("frame_warp"), source("tex_lod_scale_global")],
        );
        let keys: Vec<&str> = defs.iter().map(|d| d.key.as_str()).collect();
        assert_eq!(&keys[..2], ["frame_warp", "tex_lod_scale_global"]);
        for key in [
            "frame_warp_reach",
            "neural_rendering",
            "neural_rendering_scale",
            "upscaler",
        ] {
            assert!(keys.contains(&key), "{key}");
        }
        assert_eq!(keys.iter().filter(|k| **k == "frame_warp").count(), 1);
        assert!(!keys.contains(&"texture_distance_all"));
        assert!(!keys.contains(&"heat_haze"));
        assert_eq!(defs[0].label, "From source");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn only_the_settings_a_ports_program_reads_are_offered() {
        let dir = std::env::temp_dir().join(format!("vil-read-by-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("larp.exe");
        std::fs::write(
            &exe,
            b"MZ..upscalerupscaler_modetexture_detailframe_generationtex_lod_scale_global..",
        )
        .unwrap();
        let kept: Vec<String> = read_by(&exe, static_defs())
            .into_iter()
            .map(|d| d.key)
            .collect();
        for key in [
            "upscaler",
            "upscaler_mode",
            "texture_detail",
            "frame_generation",
            "texture_distance_all",
        ] {
            assert!(kept.iter().any(|k| k == key), "{key}");
        }
        for key in [
            "ssro_sample_count",
            "texture_level_bias",
            "upscaler_sharpening",
        ] {
            assert!(!kept.iter().any(|k| k == key), "{key}");
        }
        assert_eq!(
            read_by(&dir.join("missing.exe"), static_defs()).len(),
            static_defs().len()
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_write_replaces_the_file() {
        let dir = std::env::temp_dir().join(format!("vil-larp-settings-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("settings.ini");
        std::fs::write(&path, FILE_TEXT).unwrap();
        let changed = change(FILE_TEXT, "taa", "0").unwrap();
        write(&path, &changed).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), changed);
        assert!(!path.with_extension("ini.part").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
