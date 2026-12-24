use serde::Serialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const MAX_BYTES: u64 = 256 * 1024;
const MAX_ID: u32 = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct Reached {
    pub id: u32,
    pub percent: u8,
    pub at: Option<u64>,
}

pub(crate) fn file_in(data: &Path) -> PathBuf {
    data.join("achievements").join("progress.txt")
}

fn parse(text: &str) -> Vec<Reached> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .filter_map(|line| {
            let mut words = line.split_whitespace();
            let id: u32 = words.next()?.parse().ok()?;
            let percent: u64 = words.next()?.parse().ok()?;
            let at: u64 = words.next().map_or(Some(0), |at| at.parse().ok())?;
            (1..=MAX_ID).contains(&id).then_some(Reached {
                id,
                percent: percent.min(100) as u8,
                at: (percent >= 100 && at > 1).then_some(at),
            })
        })
        .collect()
}

pub(crate) fn read(files: &[PathBuf]) -> (usize, Vec<Reached>) {
    let mut found = 0;
    let mut best: BTreeMap<u32, Reached> = BTreeMap::new();
    for file in files {
        if !std::fs::metadata(file).is_ok_and(|m| m.is_file() && m.len() <= MAX_BYTES) {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(file) else {
            continue;
        };
        found += 1;
        for reached in parse(&text) {
            best.entry(reached.id)
                .and_modify(|old| {
                    let earlier = match (old.at, reached.at) {
                        (Some(a), Some(b)) => Some(a.min(b)),
                        (a, b) => a.or(b),
                    };
                    old.percent = old.percent.max(reached.percent);
                    old.at = earlier;
                })
                .or_insert(reached);
        }
    }
    (found, best.into_values().collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_best_of_every_port_is_shown() {
        let root = std::env::temp_dir().join(format!("dvr-achievements-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let file = |port: &str, text: &str| {
            let path = file_in(&root.join(port));
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, text).unwrap();
            path
        };
        let one = file(
            "one",
            "# id percent unlocked_unix\r\n1 100 1765000500\r\n13 27 0\r\nrubbish\r\n0 5 0\r\n",
        );
        let two = file("two", "1 100 1765000100\n13 40 0\n7 100\n9 250 1\n");
        let (found, list) = read(&[one, two, file_in(&root.join("none"))]);
        assert_eq!(found, 2);
        let row = |id, percent, at| Reached { id, percent, at };
        assert_eq!(
            list,
            [
                row(1, 100, Some(1_765_000_100)),
                row(7, 100, None),
                row(9, 100, None),
                row(13, 40, None)
            ]
        );
        std::fs::remove_dir_all(root).unwrap();
    }
}
