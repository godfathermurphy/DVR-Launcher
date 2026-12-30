use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Def {
    pub key: String,
    pub untested: bool,
    pub label: String,
    pub about: String,
    pub choices: Vec<String>,
    pub env: Option<String>,
    pub launch_only: bool,
}

const SOURCES: &[&str] = &[
    "crates/larp-game/src/settings.rs",
    "crates/leonida-game/src/settings.rs",
];

pub(crate) fn for_repo(root: &Path) -> Option<Vec<Def>> {
    SOURCES
        .iter()
        .filter_map(|source| std::fs::read_to_string(root.join(source)).ok())
        .find_map(|text| parse(&text).filter(|defs| defs.len() >= 5))
}

pub(crate) fn mandy() -> &'static [Def] {
    static DEFS: std::sync::OnceLock<Vec<Def>> = std::sync::OnceLock::new();
    DEFS.get_or_init(|| {
        serde_json::from_str(include_str!("../catalog/mandy-settings.json")).unwrap_or_default()
    })
}

const LATER_CHOICES: &[(&str, &str, &str)] = &[
    ("upscaler", "xess", "ultimate_edition"),
    ("upscaler_sharpening", "0.05", "raw_reflections"),
];

pub(crate) fn mandy_for(exe: &Path) -> Vec<Def> {
    let mut defs = mandy().to_vec();
    let marks: Vec<&str> = LATER_CHOICES.iter().map(|(_, _, mark)| *mark).collect();
    let Some(says) = crate::launch_profile::program_says(exe, &marks) else {
        return defs;
    };
    for ((key, choice, _), knows) in LATER_CHOICES.iter().zip(says) {
        if let Some(def) = defs.iter_mut().find(|def| def.key == *key && !knows) {
            def.choices.retain(|offered| offered != choice);
        }
    }
    defs
}

fn without_comments(src: &str) -> String {
    let b = src.as_bytes();
    let mut out = String::with_capacity(src.len());
    let mut i = 0;
    let mut start = 0;
    while i < b.len() {
        match b[i] {
            b'"' => {
                i += 1;
                while i < b.len() && b[i] != b'"' {
                    if b[i] == b'\\' {
                        i += 1;
                    }
                    i += 1;
                }
                i += 1;
            }
            b'\'' if i + 2 < b.len() && (b[i + 2] == b'\'' || b[i + 1] == b'\\') => {
                i += if b[i + 1] == b'\\' { 4 } else { 3 };
            }
            b'/' if b.get(i + 1) == Some(&b'/') => {
                out.push_str(&src[start..i]);
                while i < b.len() && b[i] != b'\n' {
                    i += 1;
                }
                start = i;
            }
            b'/' if b.get(i + 1) == Some(&b'*') => {
                out.push_str(&src[start..i]);
                i += 2;
                while i + 1 < b.len() && !(b[i] == b'*' && b[i + 1] == b'/') {
                    i += 1;
                }
                i += 2;
                start = i.min(b.len());
            }
            _ => i += 1,
        }
    }
    out.push_str(&src[start.min(src.len())..]);
    out
}

fn literal(s: &str, at: usize) -> Option<(String, usize)> {
    let b = s.as_bytes();
    let mut i = at;
    while i < b.len() && b[i] != b'"' {
        i += 1;
    }
    i += 1;
    let mut text = String::new();
    let mut chars = s.get(i..)?.char_indices();
    while let Some((off, c)) = chars.next() {
        match c {
            '"' => return Some((text, i + off + 1)),
            '\\' => match chars.next()?.1 {
                'n' => text.push(' '),
                't' => text.push(' '),
                '\n' => {
                    for (_, c) in chars.by_ref() {
                        if !c.is_whitespace() {
                            text.push(c);
                            break;
                        }
                    }
                }
                other => text.push(other),
            },
            c => text.push(c),
        }
    }
    None
}

fn closing(s: &str, open: usize) -> Option<usize> {
    let b = s.as_bytes();
    let mut depth = 0i32;
    let mut i = open;
    while i < b.len() {
        match b[i] {
            b'"' => {
                i += 1;
                while i < b.len() && b[i] != b'"' {
                    if b[i] == b'\\' {
                        i += 1;
                    }
                    i += 1;
                }
            }
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

fn top_level(s: &str) -> Vec<&str> {
    let b = s.as_bytes();
    let mut parts = Vec::new();
    let mut depth = 0i32;
    let mut start = 0;
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'"' => {
                i += 1;
                while i < b.len() && b[i] != b'"' {
                    if b[i] == b'\\' {
                        i += 1;
                    }
                    i += 1;
                }
            }
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth -= 1,
            b',' if depth == 0 => {
                parts.push(s[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
        i += 1;
    }
    let last = s[start..].trim();
    if !last.is_empty() {
        parts.push(last);
    }
    parts
}

fn number(item: &str) -> Option<String> {
    let item = item.trim();
    (!item.is_empty()
        && item.parse::<f64>().is_ok()
        && item
            .chars()
            .all(|c| c.is_ascii_digit() || c == '.' || c == '-'))
    .then(|| item.to_owned())
}

fn choice_texts(expr: &str, named: &HashMap<String, Vec<String>>) -> Option<Vec<String>> {
    let expr = expr.trim();
    let (list, numbers) = match expr.strip_prefix("numbers!") {
        Some(rest) => (rest.trim_start(), true),
        None => (expr, false),
    };
    if numbers || list.starts_with("&[") {
        let open = list.find('[')?;
        let close = closing(list, open)?;
        let mut out = Vec::new();
        for item in top_level(&list[open + 1..close]) {
            if let Some((text, _)) = literal(item, 0) {
                out.push(text);
            } else if let Some(text) = number(item) {
                out.push(text);
            }
        }
        Some(out)
    } else {
        named.get(expr).cloned()
    }
}

fn consts(src: &str) -> HashMap<String, Vec<String>> {
    let mut named = HashMap::new();
    let mut at = 0;
    while let Some(found) = src[at..].find("const ") {
        let start = at + found + "const ".len();
        at = start;
        let Some(colon) = src[start..].find(':') else {
            break;
        };
        let name = src[start..start + colon].trim();
        let rest = &src[start + colon + 1..];
        if !rest.trim_start().starts_with("&[Choice]") || name.contains(char::is_whitespace) {
            continue;
        }
        let Some(eq) = rest.find('=') else { continue };
        let body = &rest[eq + 1..];
        let Some(open) = body.find('[') else { continue };
        let Some(close) = closing(body, open) else {
            continue;
        };
        if let Some(list) = choice_texts(&format!("&{}", &body[open..=close]), &HashMap::new()) {
            named.insert(name.to_owned(), list);
        }
    }
    named
}

fn field<'a>(block: &'a str, name: &str) -> Option<&'a str> {
    let needle = format!("{name}:");
    top_level(block)
        .into_iter()
        .find_map(|part| part.strip_prefix(&needle).map(str::trim))
}

fn from_block(block: &str, named: &HashMap<String, Vec<String>>) -> Option<Def> {
    let text = |name: &str| {
        field(block, name)
            .and_then(|v| literal(v, 0))
            .map(|(t, _)| t)
    };
    let target = field(block, "target").unwrap_or("");
    let env = field(block, "env").and_then(|v| {
        v.starts_with("Some")
            .then(|| literal(v, 0).map(|(t, _)| t))
            .flatten()
    });
    let launch_only = target.contains("OutputSize")
        && env
            .as_deref()
            .is_none_or(|env: &str| env.starts_with("LARP_"));
    Some(Def {
        key: text("key")?,
        untested: field(block, "page").is_some_and(|p| p.contains("Untested")),
        label: text("label").unwrap_or_default(),
        about: text("about").unwrap_or_default(),
        choices: choice_texts(field(block, "choices")?, named)?,
        env,
        launch_only,
    })
}

fn from_call(args: &str, named: &HashMap<String, Vec<String>>) -> Option<Def> {
    let args = top_level(args);
    let text = |i: usize| args.get(i).and_then(|v| literal(v, 0)).map(|(t, _)| t);
    Some(Def {
        key: text(0)?,
        untested: true,
        label: text(1).unwrap_or_default(),
        about: text(2).unwrap_or_default(),
        choices: choice_texts(args.get(5)?, named)?,
        env: None,
        launch_only: false,
    })
}

fn valid(def: &Def) -> bool {
    !def.key.is_empty()
        && def.key.len() <= 64
        && def
            .key
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        && !def.choices.is_empty()
        && def.choices.len() <= 64
        && def.choices.iter().all(|c| {
            !c.is_empty() && c.len() <= 40 && !c.contains(['\n', '\r', '=', ';', '#', '[', ']'])
        })
        && def.env.as_deref().is_none_or(|e| {
            ["LARP_", "LEONIDA_"]
                .iter()
                .any(|prefix| e.starts_with(prefix))
                && e.chars()
                    .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
        })
}

pub(crate) fn parse(src: &str) -> Option<Vec<Def>> {
    let src = without_comments(src);
    let named = consts(&src);
    let head = src.find("pub const SETTINGS: &[Setting]")?;
    let open = head + src[head..].find("= &[")? + 3;
    let close = closing(&src, open)?;
    let mut defs: Vec<Def> = Vec::new();
    for item in top_level(&src[open + 1..close]) {
        let def = if let Some(rest) = item.strip_prefix("Setting") {
            let open = rest.find('{')?;
            let close = closing(rest, open)?;
            from_block(&rest[open + 1..close], &named)
        } else if let Some(rest) = item.strip_prefix("untested") {
            let open = rest.find('(')?;
            let close = closing(rest, open)?;
            from_call(&rest[open + 1..close], &named)
        } else {
            None
        };
        if let Some(def) = def.filter(valid) {
            if !defs.iter().any(|d| d.key == def.key) {
                defs.push(def);
            }
        }
    }
    (!defs.is_empty()).then_some(defs)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"
const SWITCH: &[Choice] = &[c("off", 0.0), c("on", 1.0)];
const QUALITY: &[Choice] = &[c("low", 0.0), c("medium", 1.0), c("high", 2.0), c("ultra", 3.0)];
const PEAKS: &[Choice] = numbers![400, 500, 1000];
const fn untested(key: &'static str, label: &'static str, about: &'static str, at: usize, kind: Kind, choices: &'static [Choice], when: When) -> Setting {
    Setting { key, page: Page::Untested, label, about, target: field(at, kind), choices, when, env: None }
}
pub const SETTINGS: &[Setting] = &[
    Setting {
        key: "resolution",
        page: Page::Picture,
        label: "Resolution",
        about: "Output size, \"the\" window; it has a, comma.",
        target: Target::OutputSize { width_at: 0x654, height_at: 0x658 },
        choices: &[
            c("3840x2160", size(3840, 2160)),
            c("1920x1080", size(1920, 1080)),
        ],
        when: When::Start("once, at start"),
        env: Some("LARP_RESOLUTION"),
    },
    Setting {
        key: "hdr",
        page: Page::Picture,
        label: "HDR10",
        about: "HDR10 output.",
        target: Target::Hdr,
        choices: SWITCH,
        when: When::Now,
        env: Some("LARP_HDR"),
    },
    Setting {
        key: "frame_warp",
        page: Page::Picture,
        label: "Warp",
        about: "x",
        target: Target::FrameWarp,
        choices: SWITCH,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "first_person_fov",
        page: Page::Picture,
        label: "First-person FOV",
        about: "x",
        target: Target::FirstPersonFov,
        choices: numbers![
            70, 71,
            120,
        ],
        when: When::Now,
        env: None,
    },
    Setting {
        key: "hdr_peak_brightness",
        page: Page::Picture,
        label: "Peak",
        about: "x",
        target: Target::HdrPeak,
        choices: PEAKS,
        when: When::Now,
        env: None,
    },
    untested("lighting_quality", "Lighting quality", "Quality of the lighting.", 0x4b4, Kind::I32, QUALITY, When::Now),
    untested("desired_fps", "Desired frame rate", "A rate.", 0x49c, Kind::U32, &[c("30", 30.0), c("60", 60.0)], When::Now),
];
"#;

    #[test]
    fn reads_settings_blocks_calls_and_named_choices() {
        let defs = parse(SAMPLE).unwrap();
        let keys: Vec<&str> = defs.iter().map(|d| d.key.as_str()).collect();
        assert_eq!(
            keys,
            [
                "resolution",
                "hdr",
                "frame_warp",
                "first_person_fov",
                "hdr_peak_brightness",
                "lighting_quality",
                "desired_fps"
            ]
        );
        assert!(defs[0].launch_only);
        assert_eq!(defs[0].env.as_deref(), Some("LARP_RESOLUTION"));
        assert_eq!(defs[0].choices, ["3840x2160", "1920x1080"]);
        assert_eq!(
            defs[0].about,
            "Output size, \"the\" window; it has a, comma."
        );
        assert_eq!(defs[1].choices, ["off", "on"]);
        assert!(!defs[1].untested);
        assert_eq!(defs[2].choices, ["off", "on"]);
        assert!(!defs[2].untested);
        assert_eq!(defs[3].choices, ["70", "71", "120"]);
        assert_eq!(defs[4].choices, ["400", "500", "1000"]);
        assert!(defs[5].untested);
        assert_eq!(defs[5].choices, ["low", "medium", "high", "ultra"]);
        assert_eq!(defs[6].choices, ["30", "60"]);
    }

    #[test]
    fn mandys_own_table_is_whole_and_safe() {
        let defs = mandy();
        assert_eq!(defs.len(), 158);
        assert!(defs.iter().all(valid));
        assert!(defs.iter().all(|def| !def.launch_only));
        assert!(defs.iter().all(|def| !def.label.is_empty()));
        for key in [
            "resolution",
            "frame_pacer",
            "color_grain",
            "picture_preset",
            "no_letterbox",
            "dlss_rr",
            "fsr_rr",
            "raw_reflections",
            "neural_keep_lights",
            "neural_force",
            "effect_vignettes",
            "reflection_sparkles",
            "memory_warning",
            "quiet_behind",
        ] {
            assert!(
                defs.iter().any(|def| def.key == key && !def.untested),
                "{key}"
            );
        }
        assert!(!defs.iter().any(|def| def.key == "ultimate_edition"));
        let root = std::env::temp_dir().join(format!("dvr-mandy-source-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let file = root.join("crates/leonida-game/src/settings.rs");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, SAMPLE.replace("LARP_", "LEONIDA_")).unwrap();
        let read = for_repo(&root).unwrap();
        assert_eq!(read[0].env.as_deref(), Some("LEONIDA_RESOLUTION"));
        assert!(!read[0].launch_only);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn an_older_mandy_is_offered_only_what_it_knows() {
        let dir = std::env::temp_dir().join(format!("dvr-mandy-older-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let offered = |name: &str, text: &str| {
            let exe = dir.join(name);
            std::fs::write(&exe, format!("MZ upscaler upscaler_sharpening {text}")).unwrap();
            let defs = crate::larp_settings::read_by(&exe, mandy_for(&exe));
            let has = |key: &str, choice: &str| {
                defs.iter()
                    .find(|def| def.key == key)
                    .is_some_and(|def| def.choices.iter().any(|c| c == choice))
            };
            (
                has("upscaler", "xess"),
                has("upscaler_sharpening", "0.05"),
                has("quiet_behind", "on"),
                has("upscaler", "dlss") && has("upscaler_sharpening", "0.1"),
            )
        };
        assert_eq!(offered("2.2.0.exe", ""), (false, false, false, true));
        assert_eq!(
            offered("2.2.1.exe", "raw_reflections"),
            (false, true, false, true)
        );
        assert_eq!(
            offered("2.2.5.exe", "raw_reflections ultimate_edition quiet_behind"),
            (true, true, true, true)
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn junk_gives_nothing() {
        assert!(parse("fn main() {}").is_none());
        assert!(parse(
            "pub const SETTINGS: &[Setting] = &[ Setting { key: \"a=b\", choices: SWITCH } ];"
        )
        .is_none());
    }

    #[test]
    #[ignore]
    fn reads_a_real_checkout() {
        let path = std::env::var("LARP_SOURCE").unwrap();
        let defs = parse(&std::fs::read_to_string(path).unwrap()).unwrap();
        for d in &defs {
            println!("{:28} {:5} {:?} {:?}", d.key, d.untested, d.env, d.choices);
        }
        println!("{} settings", defs.len());
        if let Some(out) = std::env::var_os("DEFS_OUT") {
            std::fs::write(out, serde_json::to_string_pretty(&defs).unwrap() + "\n").unwrap();
        }
    }
}
