use crate::larp_schema::Def;
use crate::larp_settings::{self, Section, DEFAULT};

pub(crate) const PRO: &[(&str, &str)] = &[
    ("bvh_quality", "ultra"),
    ("rt_directional_shadows", "low"),
    ("rt_lod_light_shadows", "on"),
    ("rt_dynamic_shadows", "on"),
    ("global_illumination_quality", "high"),
    ("reflection_quality", "high"),
    ("mirror_quality", "high"),
    ("directional_shadow_quality", "high"),
    ("local_shadow_quality", "high"),
    ("shadow_soft_shadows", "high"),
    ("directional_screen_space_shadow_quality", "2"),
    ("lighting_quality", "high"),
    ("particle_quality", "high"),
    ("subsurface_scatter_quality", "high"),
    ("tessellation", "high"),
    ("texture_quality", "high"),
    ("volumetrics_quality", "medium"),
    ("water_quality", "high"),
    ("async_compute_enabled", "on"),
    ("damage_models_enabled", "on"),
    ("decal_quality", "high"),
    ("decoration_texture_shift", "0"),
    ("deepsurface_quality", "high"),
    ("fur_display_quality", "high"),
    ("hair_gpu_memory_budget", "high"),
    ("hair_simulation_quality", "high"),
    ("texture_streaming_quality", "medium"),
    ("people_texture_limit", "high"),
    ("people_props_texture_limit", "high"),
    ("pom_quality", "high"),
    ("shadow_alpha_shadow_quality", "high"),
    ("shadow_alpha_tinted_shadows", "on"),
    ("shadow_grass_shadows", "high"),
    ("shadow_long_shadows", "on"),
    ("shadow_particle_shadows", "on"),
    ("tree_tessellation_enabled", "off"),
    ("vehicle_texture_limit", "ultra"),
    ("vehicle_hd_count", "2"),
    ("volumetrics_lighting_quality", "medium"),
    ("volumetrics_raymarch_resolution_unclamped", "on"),
    ("water_lighting_quality", "high"),
    ("water_simulation_quality", "high"),
    ("water_surface_wave_sim_quality", "high"),
    ("weapon_texture_limit", "medium"),
    ("map_msaa", "on"),
    ("vrs_enabled", "on"),
    ("timecycle_quality", "medium"),
];

pub(crate) fn is_pro(text: &str) -> bool {
    let hits = PRO
        .iter()
        .filter(|(key, value)| larp_settings::current(text, key) == *value)
        .count();
    hits * 2 > PRO.len()
}

fn section_of(key: &str, defs: Option<&[Def]>) -> Section {
    match defs.and_then(|defs| defs.iter().find(|d| d.key == key)) {
        Some(d) if d.untested => Section::Untested,
        Some(_) => Section::Picture,
        None => larp_settings::setting(key).map_or(Section::Picture, |s| s.section),
    }
}

pub(crate) fn apply(text: &str, pro: bool, nvidia: bool, defs: Option<&[Def]>) -> String {
    let mut wanted: Vec<(&str, &str)> = PRO.to_vec();
    wanted.push(("ray_reconstruction", if nvidia { "on" } else { DEFAULT }));
    wanted.push(("reflex", if nvidia { "boost" } else { DEFAULT }));
    let dlss = nvidia
        && matches!(
            larp_settings::current(text, "upscaler").as_str(),
            DEFAULT | "dlss"
        );
    let mut out = text.to_owned();
    for (key, value) in wanted {
        let next = if pro {
            value
        } else if larp_settings::current(&out, key) != value {
            continue;
        } else if key == "reflex" && dlss {
            "on"
        } else {
            DEFAULT
        };
        if larp_settings::current(&out, key) != next {
            out = larp_settings::set(&out, key, next, section_of(key, defs));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pro_is_written_found_and_taken_back() {
        let start = "[picture]\nupscaler = dlss\nbvh_quality = high\nshadow_long_shadows = off\n";
        let pro = apply(start, true, true, None);
        assert!(is_pro(&pro));
        assert_eq!(larp_settings::current(&pro, "bvh_quality"), "ultra");
        assert_eq!(larp_settings::current(&pro, "ray_reconstruction"), "on");
        assert_eq!(larp_settings::current(&pro, "reflex"), "boost");
        assert_eq!(larp_settings::current(&pro, "upscaler"), "dlss");

        let mine = larp_settings::set(&pro, "water_quality", "ultra", Section::Picture);
        let back = apply(&mine, false, true, None);
        assert!(!is_pro(&back));
        assert_eq!(larp_settings::current(&back, "bvh_quality"), DEFAULT);
        assert_eq!(
            larp_settings::current(&back, "water_quality"),
            "ultra",
            "a value the player changed stays"
        );
        assert_eq!(
            larp_settings::current(&back, "reflex"),
            "on",
            "Reflex stays on under DLSS"
        );
        assert_eq!(larp_settings::current(&back, "upscaler"), "dlss");
    }

    #[test]
    fn pro_reads_and_writes_old_key_names_in_place() {
        let start = "[picture]\nped_max_texture_quality = low\nvehicle_max_texture_quality = low\n";
        let pro = apply(start, true, false, None);
        assert_eq!(larp_settings::current(&pro, "people_texture_limit"), "high");
        assert_eq!(
            larp_settings::current(&pro, "vehicle_texture_limit"),
            "ultra"
        );
        assert_eq!(
            pro.matches("texture_limit").count() + pro.matches("max_texture_quality").count(),
            4,
            "each of the four texture limits once, the old names updated in place: {pro}"
        );
        assert_eq!(
            apply(&pro, true, false, None),
            pro,
            "a second press writes nothing"
        );
        let back = apply(&pro, false, false, None);
        assert_eq!(
            larp_settings::current(&back, "people_texture_limit"),
            DEFAULT
        );
    }

    #[test]
    fn pro_leaves_nvidia_only_switches_alone_on_other_cards() {
        let pro = apply("[picture]\n", true, false, None);
        assert!(is_pro(&pro));
        assert_eq!(larp_settings::current(&pro, "ray_reconstruction"), DEFAULT);
        assert_eq!(larp_settings::current(&pro, "reflex"), DEFAULT);
        assert!(!is_pro("[picture]\nbvh_quality = ultra\n"));
    }
}
