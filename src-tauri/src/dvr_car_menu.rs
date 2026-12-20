use serde::Serialize;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

pub(crate) const FOLDER: &str = "dvr_cars";
const MAIN: &str = include_str!("../mods/dvr_cars/main.lua");
const MANIFEST: &str = include_str!("../mods/dvr_cars/manifest.ini");
const DATA: &str = "cars.json";
const MENU: &str = "ViceMenu.asi";
const HOOK: &str = "ViceHook.dll";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub(crate) struct Menu {
    pub hook: bool,
    pub menu: bool,
    pub installed: bool,
}

pub(crate) struct Entry<'a> {
    pub car: &'a str,
    pub name: &'a str,
    pub latin: &'a str,
}

const DRAWN: &[(u32, u32)] = &[
    (0x20, 0x7E),
    (0xA0, 0x17F),
    (0x400, 0x4FF),
    (0x600, 0x6FF),
    (0x750, 0x77F),
    (0x1100, 0x11FF),
    (0x200C, 0x200D),
    (0x2013, 0x2014),
    (0x2018, 0x201F),
    (0x2026, 0x2026),
    (0x3000, 0x30FF),
    (0x3130, 0x318F),
    (0x3400, 0x4DBF),
    (0x4E00, 0x9FFF),
    (0xAC00, 0xD7AF),
    (0xFB50, 0xFDFF),
    (0xFE70, 0xFEFF),
    (0xFF00, 0xFFEF),
];

pub(crate) fn menu_draws(text: &str) -> bool {
    text.chars().all(|c| {
        let n = u32::from(c);
        DRAWN.iter().any(|(from, to)| (*from..=*to).contains(&n))
    })
}

fn plain_latin(text: &str) -> bool {
    !text.is_empty()
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b' ' | b'-' | b'_' | b'.'))
}

pub(crate) fn shown(car: &str, name: &str, latin: &str) -> String {
    if !name.is_empty() && menu_draws(name) {
        name.to_owned()
    } else if !latin.is_empty() {
        latin.to_owned()
    } else {
        car.to_owned()
    }
}

fn latin_of(car: &str, name: &str, latin: &str) -> String {
    if !latin.is_empty() {
        latin.to_owned()
    } else if plain_latin(name) {
        name.to_owned()
    } else {
        car.to_owned()
    }
}

fn fmix(mut k: u64) -> u64 {
    k ^= k >> 33;
    k = k.wrapping_mul(0xff51_afd7_ed55_8ccd);
    k ^= k >> 33;
    k = k.wrapping_mul(0xc4ce_b9fe_1a85_ec53);
    k ^ (k >> 33)
}

pub(crate) fn model_key(name: &str) -> u64 {
    const C1: u64 = 0x87c3_7b91_1142_53d5;
    const C2: u64 = 0x4cf5_ad43_2745_937f;
    let data = name.to_ascii_lowercase().into_bytes();
    let (mut h1, mut h2) = (0u64, 0u64);
    let mut blocks = data.chunks_exact(16);
    for block in &mut blocks {
        let mut k1 = u64::from_le_bytes(block[..8].try_into().unwrap_or_default());
        let mut k2 = u64::from_le_bytes(block[8..].try_into().unwrap_or_default());
        k1 = k1.wrapping_mul(C1).rotate_left(31).wrapping_mul(C2);
        h1 ^= k1;
        h1 = h1
            .rotate_left(27)
            .wrapping_add(h2)
            .wrapping_mul(5)
            .wrapping_add(0x52dc_e729);
        k2 = k2.wrapping_mul(C2).rotate_left(33).wrapping_mul(C1);
        h2 ^= k2;
        h2 = h2
            .rotate_left(31)
            .wrapping_add(h1)
            .wrapping_mul(5)
            .wrapping_add(0x3849_5ab5);
    }
    let tail = blocks.remainder();
    let (mut k1, mut k2) = (0u64, 0u64);
    for (i, b) in tail.iter().enumerate() {
        if i >= 8 {
            k2 ^= u64::from(*b) << ((i - 8) * 8);
        } else {
            k1 ^= u64::from(*b) << (i * 8);
        }
    }
    if tail.len() > 8 {
        h2 ^= k2.wrapping_mul(C2).rotate_left(33).wrapping_mul(C1);
    }
    if !tail.is_empty() {
        h1 ^= k1.wrapping_mul(C1).rotate_left(31).wrapping_mul(C2);
    }
    let len = data.len() as u64;
    h1 ^= len;
    h2 ^= len;
    h1 = h1.wrapping_add(h2);
    h2 = h2.wrapping_add(h1);
    fmix(h1).wrapping_add(fmix(h2))
}

pub(crate) fn data(entries: &[Entry]) -> String {
    let cars: Vec<Value> = entries
        .iter()
        .map(|e| {
            json!({
                "car": e.car,
                "name": shown(e.car, e.name, e.latin),
                "latin": latin_of(e.car, e.name, e.latin),
                "key": format!("0x{:016X}", model_key(e.car)),
            })
        })
        .collect();
    let mut text = serde_json::to_string_pretty(&json!({ "v": 1, "cars": cars }))
        .unwrap_or_else(|_| "{}".into());
    text.push('\n');
    text
}

fn has(dir: &Path, name: &str) -> bool {
    dir.join(name).is_file()
}

fn script_dir(dir: &Path) -> PathBuf {
    dir.join("scripts").join(FOLDER)
}

fn menu_dirs(candidates: &[PathBuf]) -> Vec<&PathBuf> {
    candidates
        .iter()
        .filter(|d| has(d, MENU) && has(d, HOOK))
        .collect()
}

pub(crate) fn state(candidates: &[PathBuf]) -> Menu {
    let dirs = menu_dirs(candidates);
    Menu {
        hook: candidates.iter().any(|d| has(d, HOOK)),
        menu: !dirs.is_empty(),
        installed: dirs
            .iter()
            .any(|d| script_dir(d).join("main.lua").is_file()),
    }
}

fn write_into(dir: &Path, data: &str) -> std::io::Result<bool> {
    let folder = script_dir(dir);
    let mut changed = false;
    for (name, text) in [(DATA, data), ("manifest.ini", MANIFEST), ("main.lua", MAIN)] {
        let path = folder.join(name);
        if fs::read_to_string(&path).ok().as_deref() == Some(text) {
            continue;
        }
        crate::online::write_atomic(&path, text.as_bytes())?;
        changed = true;
    }
    Ok(changed)
}

pub(crate) fn sync(candidates: &[PathBuf], data: &str, first: bool) -> Result<usize, String> {
    let mut written = 0;
    for dir in menu_dirs(candidates) {
        if !first && !script_dir(dir).join("main.lua").is_file() {
            continue;
        }
        write_into(dir, data).map_err(|_| "nolist".to_string())?;
        written += 1;
    }
    Ok(written)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn model_keys_are_the_games_64_bit_keys() {
        assert_eq!(model_key("player_story000_00"), 0x6B13_B6B4_3F95_9856);
        assert_eq!(model_key("prop_am_gurney_01a"), 0x69A9_0EE1_8852_48A2);
        assert_eq!(model_key("banshee"), 0x4892_BE1F_9E76_DE37);
        assert_eq!(model_key("BANSHEE"), model_key("banshee"));
        assert_eq!(model_key("airbus"), 0xEEBA_E6AD_3830_E800);
        assert_eq!(model_key("ambulance2"), 0x4987_C27A_FC04_1E6D);
    }

    #[test]
    fn names_the_menu_cannot_draw_fall_back_to_latin_or_the_car() {
        assert!(menu_draws("Lamborghini Huracán"));
        assert!(menu_draws("لمبرقيني هوراكان"));
        assert!(menu_draws("گاری پژو"));
        assert!(menu_draws("Жигули"));
        assert!(menu_draws("兰博基尼"));
        assert!(menu_draws("ランボ 람보"));
        assert!(menu_draws("Ślązak Göçmen"));
        assert!(!menu_draws("Lambo 🔥"));
        assert!(!menu_draws("למבורגיני"));
        assert!(!menu_draws("Λάμπο"));
        assert_eq!(shown("adder", "لمبو", ""), "لمبو");
        assert_eq!(shown("adder", "Lambo 🔥", "Lambo"), "Lambo");
        assert_eq!(shown("adder", "Lambo 🔥", ""), "adder");
        assert_eq!(shown("adder", "", ""), "adder");
        assert_eq!(latin_of("adder", "لمبو", ""), "adder");
        assert_eq!(latin_of("adder", "Lambo STO", ""), "Lambo STO");
        assert_eq!(latin_of("adder", "لمبو", "Lambo"), "Lambo");
    }

    #[test]
    fn the_data_file_has_each_cars_shown_name_and_key() {
        let text = data(&[
            Entry {
                car: "banshee",
                name: "لمبو 🔥",
                latin: "Lambo",
            },
            Entry {
                car: "adder",
                name: "",
                latin: "",
            },
        ]);
        let v: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(v["v"], 1);
        assert_eq!(
            v["cars"][0],
            json!({"car": "banshee", "name": "Lambo", "latin": "Lambo", "key": "0x4892BE1F9E76DE37"})
        );
        assert_eq!(v["cars"][1]["name"], "adder");
        assert_eq!(v["cars"][1]["latin"], "adder");
    }

    #[test]
    fn the_mod_goes_beside_vicemenu_and_is_updated_only_where_it_is() {
        let root = std::env::temp_dir().join(format!("dvr-car-menu-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let with = root.join("one").join("mods");
        let without = root.join("two").join("mods");
        let half = root.join("three").join("mods");
        fs::create_dir_all(&with).unwrap();
        fs::create_dir_all(&without).unwrap();
        fs::create_dir_all(&half).unwrap();
        fs::write(with.join(MENU), b"MZ").unwrap();
        fs::write(with.join(HOOK), b"MZ").unwrap();
        fs::write(half.join(MENU), b"MZ").unwrap();
        let dirs = vec![with.clone(), without.clone(), half.clone()];
        assert_eq!(
            state(&dirs),
            Menu {
                hook: true,
                menu: true,
                installed: false
            }
        );
        assert_eq!(sync(&dirs, "{}\n", false), Ok(0));
        assert!(!script_dir(&with).exists());
        assert_eq!(sync(&dirs, "{}\n", true), Ok(1));
        let folder = script_dir(&with);
        assert_eq!(fs::read_to_string(folder.join("main.lua")).unwrap(), MAIN);
        assert_eq!(
            fs::read_to_string(folder.join("manifest.ini")).unwrap(),
            MANIFEST
        );
        assert_eq!(fs::read_to_string(folder.join(DATA)).unwrap(), "{}\n");
        assert!(!script_dir(&without).exists() && !script_dir(&half).exists());
        assert!(state(&dirs).installed);
        assert!(!write_into(&with, "{}\n").unwrap());
        fs::write(folder.join("main.lua"), "old").unwrap();
        assert_eq!(sync(&dirs, "{\"v\":1}\n", false), Ok(1));
        assert_eq!(fs::read_to_string(folder.join("main.lua")).unwrap(), MAIN);
        assert_eq!(
            fs::read_to_string(folder.join(DATA)).unwrap(),
            "{\"v\":1}\n"
        );
        assert!(MANIFEST.contains("id = dvr_cars"));
        assert!(MAIN.contains("vh.spawn_vehicle") && MAIN.contains("cars.json"));
        let _ = fs::remove_dir_all(root);
    }
}
