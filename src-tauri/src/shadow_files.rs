use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

const PROGRAMS: &[&str] = &["922e1d0ee1e19a85", "be6ce5d849d51127"];
pub(crate) const BESIDE: &str = "shader-replace";
const SMALL_BUILD: &str = "nvidia-od";
const OURS: &str = "dvr-shader-replace";

pub(crate) fn compiler_runs_out(gpu: &str, driver: Option<(u32, u32)>) -> bool {
    crate::auto_tune::blackwell(gpu) && driver.is_some_and(|(major, _)| (616..621).contains(&major))
}

pub(crate) fn variable(prefix: &str) -> String {
    format!("{prefix}SHADER_REPLACE")
}

pub(crate) fn is_ours(folder: &Path) -> bool {
    folder.ends_with(OURS)
}

fn program_of(path: &Path) -> Option<&'static str> {
    let name = path.file_name()?.to_str()?;
    PROGRAMS
        .iter()
        .copied()
        .find(|program| name.starts_with(program))
}

fn files(root: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut folders = vec![root.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                folders.push(path);
            } else if let Ok(inside) = path.strip_prefix(root) {
                found.push(inside.to_path_buf());
            }
        }
    }
    found.sort();
    found
}

fn stamp(root: &Path, files: &[PathBuf]) -> String {
    let mut out = root.to_string_lossy().into_owned();
    for file in files {
        let about = std::fs::metadata(root.join(file)).ok();
        let size = about.as_ref().map_or(0, std::fs::Metadata::len);
        let changed = about
            .and_then(|m| m.modified().ok())
            .and_then(|at| at.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |at| at.as_millis());
        out.push_str(&format!("\n{} {size} {changed}", file.to_string_lossy()));
    }
    out
}

pub(crate) fn without_them(source: &Path, cache: &Path) -> Option<std::io::Result<PathBuf>> {
    let all = files(source);
    let has_small = |program: &str| {
        all.iter()
            .any(|file| file.starts_with(SMALL_BUILD) && program_of(file) == Some(program))
    };
    let leave_out = |file: &Path| program_of(file).is_some_and(|program| !has_small(program));
    if !all.iter().any(|file| leave_out(file)) {
        return None;
    }
    let ours = cache.join(OURS);
    let note = cache.join(format!("{OURS}.txt"));
    let stamp = stamp(source, &all);
    if ours.is_dir() && std::fs::read_to_string(&note).is_ok_and(|had| had == stamp) {
        return Some(Ok(ours));
    }
    let copy = || {
        let _ = std::fs::remove_file(&note);
        if ours.exists() {
            std::fs::remove_dir_all(&ours)?;
        }
        for file in all.iter().filter(|file| !leave_out(file)) {
            let to = ours.join(file);
            if let Some(folder) = to.parent() {
                std::fs::create_dir_all(folder)?;
            }
            std::fs::copy(source.join(file), to)?;
        }
        std::fs::write(&note, &stamp)?;
        Ok(ours.clone())
    };
    Some(copy())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_cards_and_drivers_that_run_out_are_named() {
        let card = "NVIDIA GeForce RTX 5050";
        assert!(compiler_runs_out(card, Some((616, 56))));
        assert!(compiler_runs_out(card, Some((620, 99))));
        assert!(!compiler_runs_out(card, Some((621, 47))));
        assert!(!compiler_runs_out(card, Some((610, 88))));
        assert!(!compiler_runs_out(card, None));
        assert!(!compiler_runs_out(
            "NVIDIA GeForce RTX 4060",
            Some((616, 56))
        ));
        assert_eq!(variable("LEONIDA_"), "LEONIDA_SHADER_REPLACE");
    }

    #[test]
    fn the_two_files_are_left_out_of_our_copy_and_nothing_else_is() {
        let root = std::env::temp_dir().join(format!("dvr-shadow-files-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (source, cache) = (root.join("app").join(BESIDE), root.join("cache"));
        let put = |name: &str, text: &str| {
            let at = source.join(name);
            std::fs::create_dir_all(at.parent().unwrap()).unwrap();
            std::fs::write(at, text).unwrap();
        };
        std::fs::create_dir_all(&cache).unwrap();
        put("191ecaed66eea3b1.compute.dxil", "a");
        put("nvidia-od/191ecaed66eea3b1.compute.dxil", "b");
        assert!(without_them(&source, &cache).is_none());

        put("922e1d0ee1e19a85.compute.dxil", "c");
        put("922e1d0ee1e19a85.compute.cbvs", "c");
        put("heap-2097152/922e1d0ee1e19a85.compute.dxil", "c");
        put("be6ce5d849d51127.compute.dxil", "d");
        let ours = without_them(&source, &cache).unwrap().unwrap();
        assert!(is_ours(&ours) && !is_ours(&source));
        assert_eq!(
            files(&ours),
            [
                PathBuf::from("191ecaed66eea3b1.compute.dxil"),
                PathBuf::from("nvidia-od").join("191ecaed66eea3b1.compute.dxil"),
            ]
        );
        assert_eq!(files(&source).len(), 6);

        std::fs::write(ours.join("kept"), "").unwrap();
        without_them(&source, &cache).unwrap().unwrap();
        assert!(ours.join("kept").is_file());

        put("191ecaed66eea3b1.compute.dxil", "a new build");
        without_them(&source, &cache).unwrap().unwrap();
        assert!(!ours.join("kept").exists());
        assert_eq!(
            std::fs::read_to_string(ours.join("191ecaed66eea3b1.compute.dxil")).unwrap(),
            "a new build"
        );

        put("nvidia-od/be6ce5d849d51127.compute.dxil", "e");
        let ours = without_them(&source, &cache).unwrap().unwrap();
        assert!(ours.join("be6ce5d849d51127.compute.dxil").is_file());
        assert!(!ours.join("922e1d0ee1e19a85.compute.dxil").exists());
        put("nvidia-od/922e1d0ee1e19a85.compute.dxil", "e");
        assert!(without_them(&source, &cache).is_none());
        std::fs::remove_dir_all(&root).unwrap();
    }
}
