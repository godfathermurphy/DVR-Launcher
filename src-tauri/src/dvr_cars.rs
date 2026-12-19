use crate::dvr_mod_install::{self as inst, store, Port};
use crate::dvr_mod_recipes::Dest;
use serde::Serialize;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

pub(crate) const TOOL: &str = "czft";
const MODELS: &[&str] = &["yft", "glb", "gltf", "obj"];
const EXPORT: &[&str] = &["fbx", "blend"];
const CODE: &[&str] = &["dll", "asi", "luau", "addon64", "addon"];
const CAR_FILES: &[&str] = &["_hi.zft", "_mid.zft", ".zft", ".ctex"];
const PICTURES: &str = ".ctex";
const LOADER: &str = "carloader";
const BACKUP: &str = "Czft-backup";
const LISTED: usize = 40;

#[derive(Clone, Debug, Serialize, PartialEq)]
pub(crate) struct Model {
    pub name: String,
    pub kind: &'static str,
    pub pictures: Option<bool>,
    #[serde(skip)]
    pub path: PathBuf,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub(crate) struct CarDrop {
    pub name: String,
    pub models: Vec<Model>,
    pub export: Vec<String>,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub(crate) struct Swapped {
    pub car: String,
    pub files: usize,
    pub size: u64,
    pub pictures: bool,
    pub inside: bool,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub(crate) struct View {
    pub cars: Vec<Swapped>,
    pub inside: Vec<String>,
    pub running: bool,
}

fn leaf(name: &str) -> &str {
    name.rsplit(['/', '\\']).next().unwrap_or(name)
}

fn ext(name: &str) -> String {
    leaf(name)
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default()
}

pub(crate) fn model_kind(name: &str) -> Option<&'static str> {
    if leaf(name).eq_ignore_ascii_case("dlc.rpf") {
        return Some("rpf");
    }
    let kind = ext(name);
    MODELS.iter().find(|m| **m == kind).copied()
}

fn wants_export(name: &str) -> bool {
    EXPORT.contains(&ext(name).as_str())
}

pub(crate) fn looks_like_car<'a>(names: impl IntoIterator<Item = &'a str>) -> bool {
    let mut car = false;
    for name in names {
        if CODE.contains(&ext(name).as_str()) {
            return false;
        }
        car |= model_kind(name).is_some() || wants_export(name);
    }
    car
}

fn yft_base(name: &str) -> String {
    let stem = leaf(name);
    let stem = stem.get(..stem.len().saturating_sub(4)).unwrap_or(stem);
    let lower = stem.to_ascii_lowercase();
    lower.strip_suffix("_hi").unwrap_or(&lower).to_owned()
}

fn has_pictures(model: &Path, base: &str) -> bool {
    let Some(dir) = model.parent() else {
        return false;
    };
    let wanted = [format!("{base}.ytd"), format!("{base}+hi.ytd")];
    fs::read_dir(dir).is_ok_and(|list| {
        list.flatten().any(|e| {
            let name = e.file_name().to_string_lossy().to_ascii_lowercase();
            wanted.contains(&name)
        })
    })
}

fn rank(kind: &str) -> usize {
    match kind {
        "yft" => 0,
        "rpf" => 1,
        "glb" => 2,
        "gltf" => 3,
        _ => 4,
    }
}

struct Yft {
    dir: String,
    base: String,
    rel: String,
    path: PathBuf,
    hi: bool,
}

pub(crate) fn find(name: &str, files: &[(String, PathBuf)]) -> Option<CarDrop> {
    if !looks_like_car(files.iter().map(|(rel, _)| rel.as_str())) {
        return None;
    }
    let mut models: Vec<Model> = Vec::new();
    let mut yfts: Vec<Yft> = Vec::new();
    let mut export = Vec::new();
    for (rel, path) in files {
        if wants_export(rel) {
            export.push(rel.clone());
            continue;
        }
        let Some(kind) = model_kind(rel) else {
            continue;
        };
        if kind != "yft" {
            models.push(Model {
                name: rel.clone(),
                kind,
                pictures: None,
                path: path.clone(),
            });
            continue;
        }
        let dir = rel
            .rsplit_once(['/', '\\'])
            .map(|(d, _)| d.to_ascii_lowercase())
            .unwrap_or_default();
        let found = Yft {
            base: yft_base(rel),
            dir,
            rel: rel.clone(),
            path: path.clone(),
            hi: leaf(rel).to_ascii_lowercase().ends_with("_hi.yft"),
        };
        match yfts
            .iter_mut()
            .find(|y| y.dir == found.dir && y.base == found.base)
        {
            Some(best) => {
                if found.hi && !best.hi {
                    *best = found;
                }
            }
            None => yfts.push(found),
        }
    }
    for y in yfts {
        models.push(Model {
            pictures: Some(has_pictures(&y.path, &y.base)),
            name: y.rel,
            kind: "yft",
            path: y.path,
        });
    }
    models.sort_by_key(|m| {
        (
            rank(m.kind),
            m.pictures == Some(false),
            m.name.to_ascii_lowercase(),
        )
    });
    models.truncate(LISTED);
    export.sort();
    export.truncate(LISTED);
    Some(CarDrop {
        name: name.to_owned(),
        models,
        export,
    })
}

pub(crate) fn car_of(file: &str) -> Option<(String, &'static str)> {
    let lower = leaf(file).to_ascii_lowercase();
    let (car, end) = CAR_FILES
        .iter()
        .find_map(|e| lower.strip_suffix(*e).map(|car| (car, *e)))?;
    plain_car(car).then(|| (car.to_owned(), end))
}

fn plain_car(car: &str) -> bool {
    !car.is_empty()
        && car.len() <= 64
        && car
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

fn mods_candidates(port: &Port) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    let mut add = |dir: PathBuf| {
        if !out.iter().any(|d| inst::same_path(d, &dir)) {
            out.push(dir);
        }
    };
    for dir in port.mods_dirs() {
        add(dir);
    }
    add(port.exe_dir().join("mods"));
    if let Some(root) = port.dir(Dest::Root) {
        add(root.join("mods"));
    }
    out
}

pub(crate) fn folders(port: &Port) -> Vec<PathBuf> {
    mods_candidates(port)
        .into_iter()
        .map(|d| d.join(LOADER))
        .filter(|d| d.is_dir())
        .collect()
}

pub(crate) fn inside_game(game: Option<&Path>) -> Vec<String> {
    let Some(game) = game else {
        return Vec::new();
    };
    let Ok(text) = fs::read_to_string(game.join(BACKUP).join("state.json")) else {
        return Vec::new();
    };
    let Ok(value) = serde_json::from_str::<Value>(text.trim_start_matches('\u{feff}')) else {
        return Vec::new();
    };
    let mut cars: Vec<String> = value["cars"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_ascii_lowercase)
        .filter(|c| plain_car(c))
        .collect();
    cars.sort();
    cars.dedup();
    cars
}

fn files_in(dirs: &[PathBuf]) -> Vec<(PathBuf, String, &'static str, u64)> {
    let mut out = Vec::new();
    for dir in dirs {
        let Ok(list) = fs::read_dir(dir) else {
            continue;
        };
        for entry in list.flatten() {
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            if !meta.is_file() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            if let Some((car, end)) = car_of(&name) {
                out.push((entry.path(), car, end, meta.len()));
            }
        }
    }
    out
}

pub(crate) fn swapped(dirs: &[PathBuf], inside: &[String]) -> Vec<Swapped> {
    let mut cars: Vec<Swapped> = Vec::new();
    for (_, car, end, size) in files_in(dirs) {
        let at = match cars.iter().position(|c| c.car == car) {
            Some(at) => at,
            None => {
                cars.push(Swapped {
                    inside: inside.contains(&car),
                    car,
                    files: 0,
                    size: 0,
                    pictures: false,
                });
                cars.len() - 1
            }
        };
        let c = &mut cars[at];
        c.size += size;
        if end == PICTURES {
            c.pictures = true;
        } else {
            c.files += 1;
        }
    }
    cars.retain(|c| c.files > 0);
    cars.sort_by(|a, b| a.car.cmp(&b.car));
    cars
}

pub(crate) fn view(port: &Port, running: bool) -> View {
    let inside = inside_game(port.dir(Dest::Game).as_deref());
    View {
        cars: swapped(&folders(port), &inside),
        inside,
        running,
    }
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub(crate) fn restore_in(
    dirs: &[PathBuf],
    inside: &[String],
    car: &str,
    backup: &Path,
) -> Result<usize, String> {
    let car = car.trim().to_ascii_lowercase();
    if !plain_car(&car) {
        return Err("nocar".into());
    }
    let keep_pictures = inside.contains(&car);
    let files: Vec<(PathBuf, &'static str)> = files_in(dirs)
        .into_iter()
        .filter(|(_, c, end, _)| *c == car && !(keep_pictures && *end == PICTURES))
        .map(|(path, _, end, _)| (path, end))
        .collect();
    if !files.iter().any(|(_, end)| *end != PICTURES) {
        return Err("nocar".into());
    }
    let mut moved: Vec<(PathBuf, PathBuf)> = Vec::new();
    for (path, _) in &files {
        let name = path.file_name().map(PathBuf::from).unwrap_or_default();
        let mut to = backup.join(&name);
        let mut n = 1;
        while to.exists() || moved.iter().any(|(_, t)| inst::same_path(t, &to)) {
            to = backup.join(n.to_string()).join(&name);
            n += 1;
        }
        if crate::dvr_mod_engine::move_file(path, &to).is_err() {
            for (from, to) in moved.into_iter().rev() {
                let _ = crate::dvr_mod_engine::move_file(&to, &from);
            }
            return Err("locked".into());
        }
        moved.push((path.clone(), to));
    }
    Ok(moved.len())
}

pub(crate) fn restore(port: &Port, car: &str, running: bool) -> Result<View, String> {
    if running {
        return Err("running".into());
    }
    let inside = inside_game(port.dir(Dest::Game).as_deref());
    let clean = car.trim().to_ascii_lowercase();
    if !plain_car(&clean) {
        return Err("nocar".into());
    }
    let backup = store()
        .join(port.key())
        .join("cars-backup")
        .join(format!("{clean}-{}", now()));
    restore_in(&folders(port), &inside, &clean, &backup)?;
    Ok(view(port, running))
}

fn game_dir(dir: &Path) -> bool {
    dir.join("levels.rpf").is_file() && dir.join(crate::launcher::EXE_NAME).is_file()
}

pub(crate) fn settings(
    old: Option<&str>,
    game: Option<&Path>,
    runner: &Path,
    valid_game: &dyn Fn(&str) -> bool,
) -> Option<String> {
    let mut map = old
        .and_then(|text| {
            serde_json::from_str::<serde_json::Map<String, Value>>(
                text.trim_start_matches('\u{feff}'),
            )
            .ok()
        })
        .unwrap_or_default();
    let mut changed = old.is_none();
    let have = map.get("game").and_then(Value::as_str).unwrap_or_default();
    if !valid_game(have) {
        if let Some(game) = game {
            map.insert("game".into(), Value::from(game.display().to_string()));
            changed = true;
        }
    }
    let runner = runner.display().to_string();
    if map.get("bin").and_then(Value::as_str) != Some(runner.as_str()) {
        map.insert("bin".into(), Value::from(runner));
        changed = true;
    }
    changed.then(|| Value::Object(map).to_string())
}

pub(crate) fn point(port: &Port, tool: &Path) {
    let Some(dir) = tool.parent() else {
        return;
    };
    let file = dir.join("data").join("settings.json");
    let old = fs::read_to_string(&file).ok();
    let game = port.dir(Dest::Game).filter(|g| game_dir(g));
    let valid = |text: &str| !text.trim().is_empty() && game_dir(Path::new(text.trim()));
    if let Some(text) = settings(
        old.as_deref(),
        game.as_deref(),
        &port.translation_runner(),
        &valid,
    ) {
        let _ = fs::create_dir_all(dir.join("data"));
        let _ = fs::write(&file, text);
    }
}

pub(crate) fn open(port: &Port, file: Option<&Path>) -> Result<(), String> {
    if let Some(file) = file {
        let known = model_kind(&file.to_string_lossy()).is_some();
        if !file.is_absolute() || !file.is_file() || !known {
            return Err("nomodel".into());
        }
    }
    inst::read_manifest(&port.key(), TOOL)
        .and_then(|m| m.tool)
        .filter(|t| t.is_file())
        .ok_or("notinstalled")?;
    inst::open_tool_with(TOOL, port, file)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("dvr-cars-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn put(path: &Path, bytes: &[u8]) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }

    fn listed(root: &Path, rels: &[&str]) -> Vec<(String, PathBuf)> {
        rels.iter()
            .map(|r| {
                let path = root.join(r);
                put(&path, b"x");
                ((*r).to_owned(), path)
            })
            .collect()
    }

    #[test]
    fn car_model_files_are_told_apart_from_mods() {
        let root = scratch("tell");
        let gta5 = listed(
            &root,
            &[
                "Adder/adder.yft",
                "Adder/adder_hi.yft",
                "Adder/adder.ytd",
                "Adder/readme.txt",
                "Banshee/banshee_hi.yft",
            ],
        );
        let found = find("Adder", &gta5).unwrap();
        let names: Vec<(&str, &str, Option<bool>)> = found
            .models
            .iter()
            .map(|m| (m.name.as_str(), m.kind, m.pictures))
            .collect();
        assert_eq!(
            names,
            [
                ("Adder/adder_hi.yft", "yft", Some(true)),
                ("Banshee/banshee_hi.yft", "yft", Some(false)),
            ]
        );
        assert_eq!(found.models[0].path, root.join("Adder/adder_hi.yft"));
        assert!(found.export.is_empty());

        let hi_ytd = listed(&root, &["Comet/comet.yft", "Comet/comet+hi.ytd"]);
        let found = find("Comet", &hi_ytd).unwrap();
        assert_eq!(found.models[0].pictures, Some(true));

        let blender = listed(
            &root,
            &[
                "Car/body.glb",
                "Car/scene.gltf",
                "Car/scene.bin",
                "Car/old.obj",
                "Car/old.mtl",
                "Car/source.blend",
                "Car/export.FBX",
            ],
        );
        let found = find("Car", &blender).unwrap();
        let kinds: Vec<&str> = found.models.iter().map(|m| m.kind).collect();
        assert_eq!(kinds, ["glb", "gltf", "obj"]);
        assert!(found.models.iter().all(|m| m.pictures.is_none()));
        assert_eq!(found.export, ["Car/export.FBX", "Car/source.blend"]);

        let only_blend = listed(&root, &["Car2/model.blend"]);
        let found = find("Car2", &only_blend).unwrap();
        assert!(found.models.is_empty());
        assert_eq!(found.export, ["Car2/model.blend"]);

        let addon = listed(&root, &["Pack/dlc.rpf", "Pack/other.rpf"]);
        let found = find("Pack", &addon).unwrap();
        assert_eq!(found.models.len(), 1);
        assert_eq!(
            (found.models[0].name.as_str(), found.models[0].kind),
            ("Pack/dlc.rpf", "rpf")
        );

        let a_mod = listed(&root, &["Mod/Thing.asi", "Mod/car.yft"]);
        assert!(find("Mod", &a_mod).is_none());
        let plain = listed(&root, &["Plain/Thing.dll", "Plain/thing.ini"]);
        assert!(find("Plain", &plain).is_none());
        assert!(find("Other", &listed(&root, &["Other/x.rpf"])).is_none());
        assert!(!looks_like_car(["a/readme.txt", "a/b.ytd"]));
        assert!(looks_like_car(["a/b.GLB"]));
        assert_eq!(model_kind(r"C:\Cars\DLC.RPF"), Some("rpf"));
        assert_eq!(model_kind("x.fbx"), None);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn swapped_cars_are_read_from_each_carloader_folder() {
        let root = scratch("list");
        let one = root.join("mods").join(LOADER);
        let two = root.join("bin").join("mods").join(LOADER);
        put(&one.join("meritlx_hi.zft"), &[0; 10]);
        put(&one.join("meritlx_mid.zft"), &[0; 5]);
        put(&one.join("meritlx.zft"), &[0; 3]);
        put(&one.join("meritlx.ctex"), &[0; 7]);
        put(&one.join("archives.txt"), b"x");
        put(&one.join("onlypics.ctex"), b"x");
        put(&two.join("Comet_HI.ZFT"), &[0; 4]);
        put(&two.join("meritlx_hi.zft"), &[0; 2]);
        fs::create_dir_all(one.join("sub_hi.zft")).unwrap();
        let cars = swapped(&[one.clone(), two.clone()], &["comet".to_owned()]);
        assert_eq!(
            cars,
            [
                Swapped {
                    car: "comet".into(),
                    files: 1,
                    size: 4,
                    pictures: false,
                    inside: true
                },
                Swapped {
                    car: "meritlx".into(),
                    files: 4,
                    size: 27,
                    pictures: true,
                    inside: false
                },
            ]
        );
        assert_eq!(car_of("x/adder_hi.zft"), Some(("adder".into(), "_hi.zft")));
        assert_eq!(car_of("ADDER_MID.zft"), Some(("adder".into(), "_mid.zft")));
        assert_eq!(car_of("adder.ctex"), Some(("adder".into(), ".ctex")));
        assert_eq!(car_of("_hi.zft"), None);
        assert_eq!(car_of("a b_hi.zft"), None);
        assert_eq!(car_of("archives.txt"), None);
        assert!(swapped(&[root.join("none")], &[]).is_empty());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn a_car_goes_back_by_moving_its_files_aside_not_deleting_them() {
        let root = scratch("restore");
        let one = root.join("mods").join(LOADER);
        let two = root.join("bin").join("mods").join(LOADER);
        for name in ["adder_hi.zft", "adder_mid.zft", "adder.zft", "adder.ctex"] {
            put(&one.join(name), name.as_bytes());
        }
        put(&one.join("adderx_hi.zft"), b"other");
        put(&one.join("carloader.txt"), b"keep");
        put(&two.join("adder_hi.zft"), b"second");
        let backup = root.join("backup");
        let dirs = [one.clone(), two.clone()];
        assert_eq!(restore_in(&dirs, &[], "ADDER", &backup), Ok(5));
        for name in ["adder_hi.zft", "adder_mid.zft", "adder.zft", "adder.ctex"] {
            assert!(!one.join(name).exists(), "{name}");
            assert_eq!(fs::read(backup.join(name)).unwrap(), name.as_bytes());
        }
        assert_eq!(
            fs::read(backup.join("1").join("adder_hi.zft")).unwrap(),
            b"second"
        );
        assert!(one.join("adderx_hi.zft").is_file());
        assert!(one.join("carloader.txt").is_file());
        assert_eq!(swapped(&dirs, &[]).len(), 1);

        assert_eq!(
            restore_in(&dirs, &[], "adder", &root.join("again")),
            Err("nocar".to_owned())
        );
        assert_eq!(
            restore_in(&dirs, &[], "../adderx", &root.join("bad")),
            Err("nocar".to_owned())
        );

        put(&one.join("comet_hi.zft"), b"car");
        put(&one.join("comet.ctex"), b"pics");
        let kept = root.join("kept");
        assert_eq!(
            restore_in(&dirs, &["comet".to_owned()], "comet", &kept),
            Ok(1)
        );
        assert!(one.join("comet.ctex").is_file());
        assert!(kept.join("comet_hi.zft").is_file());
        put(&one.join("pics.ctex"), b"pics");
        assert_eq!(
            restore_in(&dirs, &[], "pics", &root.join("pics")),
            Err("nocar".to_owned())
        );
        assert!(one.join("pics.ctex").is_file());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn cars_put_inside_the_game_file_are_read_from_czft_backup() {
        let root = scratch("inside");
        assert!(inside_game(Some(&root)).is_empty());
        assert!(inside_game(None).is_empty());
        put(
            &root.join(BACKUP).join("state.json"),
            "\u{feff}{\"cars\":[\"Comet\",\"adder\",\"../x\",\"adder\"],\"tables\":[]}".as_bytes(),
        );
        assert_eq!(inside_game(Some(&root)), ["adder", "comet"]);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn czft_is_pointed_at_the_game_and_the_chosen_port() {
        let game = Path::new(r"E:\Games\GTA VI");
        let runner = Path::new(r"E:\Ports\vodka");
        let never = |_: &str| false;
        let always = |_: &str| true;
        let fresh = settings(None, Some(game), runner, &never).unwrap();
        let v: Value = serde_json::from_str(&fresh).unwrap();
        assert_eq!(v["game"], game.display().to_string());
        assert_eq!(v["bin"], runner.display().to_string());
        assert!(v.get("archive").is_none());

        let kept =
            r#"{"game":"D:\\Mine","bin":"E:\\Ports\\vodka","install":false,"archive":false}"#;
        assert_eq!(settings(Some(kept), Some(game), runner, &always), None);

        let other_port = r#"{"game":"D:\\Mine","bin":"E:\\Ports\\larp","install":true}"#;
        let moved = settings(Some(other_port), Some(game), runner, &always).unwrap();
        let v: Value = serde_json::from_str(&moved).unwrap();
        assert_eq!(v["game"], r"D:\Mine");
        assert_eq!(v["bin"], runner.display().to_string());
        assert_eq!(v["install"], true);

        let broken = settings(Some("not json"), None, runner, &never).unwrap();
        let v: Value = serde_json::from_str(&broken).unwrap();
        assert!(v.get("game").is_none());
        assert_eq!(v["bin"], runner.display().to_string());
    }
}
