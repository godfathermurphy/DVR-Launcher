use std::io::Read;
use std::path::{Path, PathBuf};

pub(crate) const SOURCE: &str = "Americas Launcher";
pub(crate) const PAGE: &str = "https://github.com/isaac-btw/AmericasLauncher/tree/main/saves";
const INDEX_URL: &str =
    "https://raw.githubusercontent.com/isaac-btw/AmericasLauncher/main/saves/index.json";
const BASE_URL: &str = "https://raw.githubusercontent.com/isaac-btw/AmericasLauncher/main/saves/";
const MAX_ZIP: u64 = 64 << 20;

pub(crate) fn clean_name(file: &str) -> Option<String> {
    let stem = file
        .strip_suffix(".zip")
        .or_else(|| file.strip_suffix(".ZIP"))?;
    let mut out = String::new();
    for c in stem.chars() {
        if c.is_ascii_alphanumeric() || c == ' ' || c == '-' || c == '_' {
            out.push(c);
        } else if c == '%' && !out.ends_with(' ') && !out.is_empty() {
            out.push(' ');
        }
    }
    let words: Vec<&str> = out.split_whitespace().collect();
    let mut name = words.join(" ");
    if let Some(rest) = stem.strip_prefix('%') {
        let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
        if !digits.is_empty() {
            let tail = rest[digits.len()..].trim();
            name = format!("{} {digits}", tail.trim()).trim().to_owned();
        }
    }
    let name: String = name.chars().take(60).collect();
    let name = name.trim().trim_end_matches(['-', ' ']).to_owned();
    (!name.is_empty()).then_some(name)
}

fn get(url: &str, max: u64) -> Result<Vec<u8>, String> {
    let response = crate::net::agent()
        .get(url)
        .set("User-Agent", crate::brand::USER_AGENT)
        .timeout(std::time::Duration::from_secs(120))
        .call()
        .map_err(|e| e.to_string())?;
    let mut body = Vec::new();
    response
        .into_reader()
        .take(max + 1)
        .read_to_end(&mut body)
        .map_err(|e| e.to_string())?;
    if body.len() as u64 > max {
        return Err("the file is larger than expected".into());
    }
    Ok(body)
}

pub(crate) fn list() -> Result<Vec<(String, String)>, String> {
    let body = get(INDEX_URL, 1 << 20)?;
    let names: Vec<String> = serde_json::from_slice(&body).map_err(|e| e.to_string())?;
    Ok(names
        .into_iter()
        .filter(|n| {
            n.to_ascii_lowercase().ends_with(".zip")
                && !n.contains(['/', '\\'])
                && !n.contains("..")
        })
        .filter_map(|n| clean_name(&n).map(|c| (n, c)))
        .collect())
}

fn encode(name: &str) -> String {
    name.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

pub(crate) fn fetch(file: &str, workspace: &Path) -> Result<String, String> {
    let known = list()?;
    let (_, clean) = known
        .iter()
        .find(|(f, _)| f == file)
        .ok_or("That save is no longer in the list.")?;
    let dir = workspace.join("downloads").join("story-saves");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let zip: PathBuf = dir.join(format!("{clean}.zip"));
    let bytes = get(&format!("{BASE_URL}{}", encode(file)), MAX_ZIP)?;
    std::fs::write(&zip, &bytes).map_err(|e| e.to_string())?;
    let root = workspace.join("checkpoints");
    let result = match crate::save_zip::import(&root, &zip) {
        Ok((name, _)) => Ok(name),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Ok(clean.clone()),
        Err(e) => Err(e.to_string()),
    };
    let _ = std::fs::remove_file(&zip);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_fit_the_checkpoint_rules() {
        assert_eq!(clean_name("%100 Story.zip").as_deref(), Some("Story 100"));
        assert_eq!(
            clean_name("Chapter 1 - Missions 1-19.zip").as_deref(),
            Some("Chapter 1 - Missions 1-19")
        );
        assert_eq!(
            clean_name("Modded Starter - Maxed Everything!!!!.zip").as_deref(),
            Some("Modded Starter - Maxed Everything")
        );
        assert_eq!(clean_name("readme.txt"), None);
        for n in [
            "%20 Story.zip",
            "Chapter 2 - Can control both characters.zip",
        ] {
            let c = clean_name(n).unwrap();
            assert!(
                c.len() <= 60
                    && c.bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b" _-".contains(&b)),
                "{c}"
            );
        }
    }

    #[test]
    #[ignore]
    fn real_list_and_import() {
        let list = list().unwrap();
        assert!(list.len() >= 5);
        let ws = std::env::temp_dir().join(format!("dvr-story-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&ws);
        let name = fetch("Chapter 3 - Start.zip", &ws).unwrap();
        println!("imported {name}");
        assert!(ws
            .join("checkpoints")
            .join(format!("Checkpoint - {name}"))
            .is_dir());
        assert_eq!(fetch("Chapter 3 - Start.zip", &ws).unwrap(), name);
        let _ = std::fs::remove_dir_all(&ws);
    }

    #[test]
    fn file_names_are_escaped_for_the_address() {
        assert_eq!(encode("%100 Story.zip"), "%25100%20Story.zip");
        assert_eq!(
            encode("Chapter 1 - Jason House.zip"),
            "Chapter%201%20-%20Jason%20House.zip"
        );
    }
}
