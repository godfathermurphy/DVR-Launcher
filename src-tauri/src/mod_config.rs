use crate::dvr_mod_install::{manifests, store, Port};
use crate::dvr_mod_recipes::Dest;
use serde::{Deserialize, Serialize};
use std::fs;
use std::ops::Range;
use std::path::{Path, PathBuf};

const MAX_BYTES: u64 = 512 * 1024;
const MAX_ENTRIES: usize = 400;
const MAX_ABOUT: usize = 400;
const MAX_VALUE: usize = 4096;
const NOT_SETTINGS: &[&str] = &[
    "manifest", "desktop", "skin", "mod", "app", "package", "bindings", "reshade", "reshade2",
    "reshade3",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Kind {
    Flag,
    Number,
    Text,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Entry {
    pub id: String,
    pub section: String,
    pub key: String,
    pub value: String,
    pub kind: Kind,
    pub about: String,
    #[serde(skip)]
    span: Range<usize>,
    #[serde(skip)]
    quoted: Option<char>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct ConfigFile {
    pub path: PathBuf,
    pub name: String,
    pub file: String,
    #[serde(rename = "mod")]
    pub owner: Option<String>,
    pub entries: Vec<Entry>,
    pub changed: bool,
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct Change {
    pub id: String,
    pub from: String,
    pub to: String,
}

fn ext(path: &Path) -> String {
    path.extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default()
}

fn stem(path: &Path) -> String {
    path.file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn kind_of(value: &str, about: &str) -> Kind {
    const WORDS: &[&str] = &["true", "false", "on", "off", "yes", "no"];
    if WORDS.contains(&value.to_ascii_lowercase().as_str()) {
        return Kind::Flag;
    }
    if value == "0" || value == "1" {
        let about: String = about.chars().filter(|c| !c.is_whitespace()).collect();
        if about.contains("0=") && about.contains("1=") && !about.contains("2=") {
            return Kind::Flag;
        }
    }
    if value.parse::<f64>().is_ok_and(f64::is_finite) && !value.contains(['e', 'E']) {
        Kind::Number
    } else {
        Kind::Text
    }
}

fn is_comment(line: &str) -> bool {
    line.starts_with([';', '#']) || line.starts_with("//")
}

fn value_span(text: &str, start: usize, toml: bool) -> Option<(Range<usize>, Option<char>)> {
    let rest = &text[start..];
    let lead = rest.len() - rest.trim_start().len();
    let (start, rest) = (start + lead, rest.trim_start());
    if let Some(quote) = rest.chars().next().filter(|c| matches!(c, '"' | '\'')) {
        if rest.starts_with("\"\"\"") || rest.starts_with("'''") {
            return None;
        }
        let mut escaped = false;
        for (at, c) in rest.char_indices().skip(1) {
            match c {
                _ if escaped => escaped = false,
                '\\' if quote == '"' && toml => escaped = true,
                _ if c == quote => {
                    let after = rest[at + 1..].trim_start();
                    let clean = after.is_empty() || after.starts_with([';', '#']);
                    if clean {
                        return Some((start + 1..start + at, Some(quote)));
                    }
                    break;
                }
                _ => {}
            }
        }
        if toml {
            return None;
        }
    }
    if toml && rest.starts_with(['[', '{']) {
        return None;
    }
    let mut end = rest.len();
    let mut before = ' ';
    for (at, c) in rest.char_indices() {
        if matches!(c, ';' | '#') && (before.is_whitespace() || (toml && c == '#')) {
            end = at;
            break;
        }
        before = c;
    }
    Some((start..start + rest[..end].trim_end().len(), None))
}

fn lines_of(text: &str, toml: bool) -> Vec<Entry> {
    let mut out: Vec<Entry> = Vec::new();
    let mut section = String::new();
    let mut about: Vec<&str> = Vec::new();
    let mut at = 0;
    for raw in text.split_inclusive('\n') {
        let start = at;
        at += raw.len();
        let line = raw.trim_end_matches(['\n', '\r']);
        let trimmed = line.trim();
        if trimmed.is_empty() {
            about.clear();
            continue;
        }
        if is_comment(trimmed) {
            about.push(trimmed.trim_start_matches([';', '#', '/', ' ', '-', '=']));
            continue;
        }
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            section = trimmed.trim_matches(['[', ']']).trim().to_owned();
            about.clear();
            continue;
        }
        let Some(equals) = line.find('=') else {
            about.clear();
            continue;
        };
        let key = line[..equals].trim().trim_matches('"').to_owned();
        let words: Vec<&str> = std::mem::take(&mut about);
        if key.is_empty() || out.len() >= MAX_ENTRIES {
            continue;
        }
        let Some((span, quoted)) = value_span(line, equals + 1, toml) else {
            continue;
        };
        let mut about: String = words
            .into_iter()
            .filter(|w| !w.trim().is_empty())
            .collect::<Vec<_>>()
            .join("\n");
        if about.is_empty() {
            let tail = line[span.end..].trim_start_matches(['"', '\'']).trim();
            if is_comment(tail) {
                about = tail.trim_start_matches([';', '#', '/', ' ']).to_owned();
            }
        }
        let value = line[span.clone()].to_owned();
        let kind = match quoted {
            Some(_) => Kind::Text,
            None => kind_of(&value, &about),
        };
        let twins = out
            .iter()
            .filter(|e| e.section == section && e.key == key)
            .count();
        out.push(Entry {
            id: format!("{section}\u{1f}{key}\u{1f}{twins}"),
            section: section.clone(),
            key,
            value,
            kind,
            about: about.chars().take(MAX_ABOUT).collect(),
            span: start + span.start..start + span.end,
            quoted,
        });
    }
    out
}

struct Json<'a> {
    text: &'a str,
    at: usize,
    out: Vec<Entry>,
}

impl Json<'_> {
    fn space(&mut self) {
        let rest = &self.text[self.at..];
        self.at += rest.len() - rest.trim_start().len();
    }

    fn eat(&mut self, c: char) -> bool {
        self.space();
        let found = self.text[self.at..].starts_with(c);
        self.at += if found { c.len_utf8() } else { 0 };
        found
    }

    fn string(&mut self) -> Option<Range<usize>> {
        if !self.eat('"') {
            return None;
        }
        let start = self.at;
        let mut escaped = false;
        for (at, c) in self.text[start..].char_indices() {
            match c {
                _ if escaped => escaped = false,
                '\\' => escaped = true,
                '"' => {
                    self.at = start + at + 1;
                    return Some(start..start + at);
                }
                _ => {}
            }
        }
        None
    }

    fn value(&mut self, path: &mut Vec<String>, shown: bool) -> Option<()> {
        self.space();
        match self.text[self.at..].chars().next()? {
            '{' => {
                self.eat('{');
                if self.eat('}') {
                    return Some(());
                }
                loop {
                    let key = self.string()?;
                    let key = serde_json::from_str(&format!("\"{}\"", &self.text[key])).ok()?;
                    self.eat(':').then_some(())?;
                    path.push(key);
                    self.value(path, shown && path.len() <= 5)?;
                    path.pop();
                    if !self.eat(',') {
                        return self.eat('}').then_some(());
                    }
                }
            }
            '[' => {
                self.eat('[');
                if self.eat(']') {
                    return Some(());
                }
                loop {
                    self.value(path, false)?;
                    if !self.eat(',') {
                        return self.eat(']').then_some(());
                    }
                }
            }
            '"' => {
                let span = self.string()?;
                let value: String =
                    serde_json::from_str(&format!("\"{}\"", &self.text[span.clone()])).ok()?;
                self.add(path, value, span, Some('"'), shown);
                Some(())
            }
            _ => {
                let rest = &self.text[self.at..];
                let len = rest
                    .find(|c: char| c == ',' || c == '}' || c == ']' || c.is_whitespace())
                    .unwrap_or(rest.len());
                let span = self.at..self.at + len;
                self.at += len;
                let value = self.text[span.clone()].to_owned();
                if value != "null" {
                    self.add(path, value, span, None, shown);
                }
                Some(())
            }
        }
    }

    fn add(
        &mut self,
        path: &[String],
        value: String,
        span: Range<usize>,
        quoted: Option<char>,
        shown: bool,
    ) {
        let Some((key, parents)) = path.split_last().filter(|_| shown) else {
            return;
        };
        if key.starts_with('$') || self.out.len() >= MAX_ENTRIES {
            return;
        }
        self.out.push(Entry {
            id: path.join("\u{1f}"),
            section: parents.join(" / "),
            key: key.clone(),
            kind: match quoted {
                Some(_) => Kind::Text,
                None => kind_of(&value, ""),
            },
            value,
            about: String::new(),
            span,
            quoted,
        });
    }
}

fn json_of(text: &str) -> Vec<Entry> {
    if serde_json::from_str::<serde_json::Value>(text).is_err() {
        return Vec::new();
    }
    let mut json = Json {
        text,
        at: 0,
        out: Vec::new(),
    };
    match json.value(&mut Vec::new(), true) {
        Some(()) => json.out,
        None => Vec::new(),
    }
}

fn entries_of(path: &Path, text: &str) -> Vec<Entry> {
    let mark = if text.starts_with('\u{feff}') { 3 } else { 0 };
    let mut entries = match ext(path).as_str() {
        "json" => json_of(&text[mark..]),
        "toml" => lines_of(&text[mark..], true),
        _ => lines_of(&text[mark..], false),
    };
    for entry in &mut entries {
        entry.span = entry.span.start + mark..entry.span.end + mark;
    }
    entries
}

fn read(path: &Path) -> Option<String> {
    let meta = fs::metadata(path).ok()?;
    (meta.is_file() && meta.len() <= MAX_BYTES)
        .then(|| fs::read(path).ok())
        .flatten()
        .and_then(|bytes| String::from_utf8(bytes).ok())
}

fn may_hold_settings(path: &Path, beside_its_mod: bool) -> bool {
    let name = stem(path).to_ascii_lowercase();
    if NOT_SETTINGS.contains(&name.as_str()) {
        return false;
    }
    match ext(path).as_str() {
        "ini" | "toml" | "cfg" | "conf" => true,
        "json" => {
            beside_its_mod
                || ["config", "settings", "options"]
                    .iter()
                    .any(|word| name.contains(word))
        }
        _ => false,
    }
}

fn files_in(dir: &Path) -> impl Iterator<Item = PathBuf> {
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
}

fn is_code(path: &Path) -> bool {
    matches!(ext(path).as_str(), "dll" | "asi" | "luau" | "lua")
}

fn beside(code: &Path) -> Vec<PathBuf> {
    let Some(dir) = code.parent() else {
        return Vec::new();
    };
    let name = stem(code).to_ascii_lowercase();
    files_in(dir)
        .filter(|path| !is_code(path) && stem(path).to_ascii_lowercase() == name)
        .flat_map(|path| {
            if path.is_dir() {
                files_in(&path)
                    .filter(|file| ext(file) != "json" || may_hold_settings(file, false))
                    .collect()
            } else {
                vec![path]
            }
        })
        .collect()
}

fn same(a: &Path, b: &Path) -> bool {
    a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase()
}

fn found(port: &Port) -> Vec<(PathBuf, Option<String>)> {
    let mut out: Vec<(PathBuf, Option<String>)> = Vec::new();
    let mut add = |path: PathBuf, owner: Option<&str>, near: bool| {
        if may_hold_settings(&path, near) && !out.iter().any(|(p, _)| same(p, &path)) {
            out.push((path, owner.map(str::to_owned)));
        }
    };
    for installed in manifests(&port.key()) {
        let id = Some(installed.id.as_str());
        for file in &installed.files {
            add(file.clone(), id, false);
            if is_code(file) {
                for path in beside(file) {
                    add(path, id, true);
                }
            }
        }
    }
    let mut dirs = port.mods_dirs();
    for dir in dirs.clone() {
        dirs.push(dir.join("plugins"));
    }
    if let Some(vise) = port.dir(Dest::Vise) {
        dirs.push(vise.join("plugins"));
        dirs.push(vise.join("scripts"));
    }
    if let Some(viper) = port.dir(Dest::Viper) {
        dirs.push(viper.join("mods"));
    }
    for dir in dirs {
        for file in files_in(&dir).filter(|file| file.is_file()) {
            if is_code(&file) {
                for path in beside(&file) {
                    add(path, None, true);
                }
            } else {
                add(file, None, false);
            }
        }
    }
    out
}

fn backup_of(port: &Port, path: &Path) -> PathBuf {
    let name = crate::diagnose::sha256(path.to_string_lossy().to_lowercase().as_bytes());
    store()
        .join(port.key())
        .join("config-before")
        .join(format!("{}.bak", &name[..24]))
}

pub(crate) fn list(port: &Port) -> Vec<ConfigFile> {
    let mut out: Vec<ConfigFile> = found(port)
        .into_iter()
        .filter_map(|(path, owner)| {
            let text = read(&path)?;
            let entries = entries_of(&path, &text);
            let changed = fs::read(backup_of(port, &path)).is_ok_and(|old| old != text.as_bytes());
            (!entries.is_empty()).then(|| ConfigFile {
                name: stem(&path),
                file: path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                path,
                owner,
                entries,
                changed,
            })
        })
        .collect();
    out.sort_by_key(|file| (file.name.to_lowercase(), file.path.clone()));
    out
}

fn known(port: &Port, path: &Path) -> Result<PathBuf, String> {
    found(port)
        .into_iter()
        .map(|(file, _)| file)
        .find(|file| same(file, path))
        .ok_or_else(|| "This file is not a settings file of an installed mod.".to_owned())
}

fn written(entry: &Entry, to: &str) -> Result<String, String> {
    let bad = || msg!("{key} does not take that value.", key = entry.key);
    if to.len() > MAX_VALUE || to.contains(['\n', '\r', '\0']) {
        return Err(bad());
    }
    match entry.quoted {
        Some('"') => serde_json::to_string(to)
            .map(|text| text[1..text.len() - 1].to_owned())
            .map_err(|_| bad()),
        Some(quote) if to.contains(quote) => Err(bad()),
        Some(_) => Ok(to.to_owned()),
        None => {
            let to = to.trim();
            let fits = match entry.kind {
                Kind::Number => to.parse::<f64>().is_ok_and(f64::is_finite),
                Kind::Flag => kind_of(to, &entry.about) == Kind::Flag,
                Kind::Text => {
                    !to.starts_with([';', '#']) && !to.contains(" ;") && !to.contains(" #")
                }
            };
            fits.then(|| to.to_owned()).ok_or_else(bad)
        }
    }
}

fn apply(path: &Path, text: &str, changes: &[Change]) -> Result<String, String> {
    let entries = entries_of(path, text);
    let mut edits = Vec::new();
    for change in changes {
        let entry = entries
            .iter()
            .find(|entry| entry.id == change.id && entry.value == change.from)
            .ok_or_else(|| {
                String::from(msg_str!(
                    "The mod changed this file in the meantime. Open its settings again."
                ))
            })?;
        edits.push((entry.span.clone(), written(entry, &change.to)?));
    }
    edits.sort_by_key(|(span, _)| std::cmp::Reverse(span.start));
    let mut out = text.to_owned();
    for (span, value) in edits {
        out.replace_range(span, &value);
    }
    let after = entries_of(path, &out);
    if after.len() != entries.len() {
        return Err("The new values would break this file, so it was left as it was.".into());
    }
    Ok(out)
}

pub(crate) fn save(port: &Port, path: &Path, changes: &[Change]) -> Result<(), String> {
    let path = known(port, path)?;
    let text = read(&path).ok_or("Could not read the mod's settings file.")?;
    let next = apply(&path, &text, changes)?;
    if next == text {
        return Ok(());
    }
    let failed = |error: std::io::Error| msg!("Could not save the settings file: {error}");
    let backup = backup_of(port, &path);
    if !backup.exists() {
        if let Some(dir) = backup.parent() {
            fs::create_dir_all(dir).map_err(failed)?;
        }
        fs::write(&backup, &text).map_err(failed)?;
    }
    crate::auto_tune::write_atomic(&path, &next).map_err(failed)
}

pub(crate) fn restore(port: &Port, path: &Path) -> Result<(), String> {
    let path = known(port, path)?;
    let backup = backup_of(port, &path);
    let Ok(text) = fs::read_to_string(&backup) else {
        return Ok(());
    };
    crate::auto_tune::write_atomic(&path, &text)
        .map_err(|error| msg!("Could not save the settings file: {error}"))?;
    let _ = fs::remove_file(backup);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn change(entries: &[Entry], key: &str, to: &str) -> Change {
        let entry = entries.iter().find(|e| e.key == key).unwrap();
        Change {
            id: entry.id.clone(),
            from: entry.value.clone(),
            to: to.into(),
        }
    }

    #[test]
    fn an_ini_changes_only_the_value_asked_for() {
        let path = Path::new("x/mod.settings.ini");
        let text = "\u{feff}; made by the mod\r\n[menu]\r\n; 0 = off   1 = on\r\ngod=0\r\ntraffic = 4 ; how many\r\nopen=NEXT\r\nrecent=\r\n[keys]\r\nopen=F4\r\n";
        let entries = entries_of(path, text);
        let kinds: Vec<_> = entries.iter().map(|e| (e.key.as_str(), e.kind)).collect();
        assert_eq!(
            kinds,
            [
                ("god", Kind::Flag),
                ("traffic", Kind::Number),
                ("open", Kind::Text),
                ("recent", Kind::Text),
                ("open", Kind::Text)
            ]
        );
        assert_eq!(entries[1].about, "how many");
        let next = apply(
            path,
            text,
            &[
                change(&entries, "god", "1"),
                change(&entries, "traffic", "2.5"),
                change(&entries, "recent", "blista"),
            ],
        )
        .unwrap();
        assert_eq!(
            next,
            text.replace("god=0", "god=1")
                .replace("traffic = 4 ", "traffic = 2.5 ")
                .replace("recent=", "recent=blista")
        );
        for bad in ["fast", "", "1\n[x]"] {
            assert!(apply(path, text, &[change(&entries, "traffic", bad)]).is_err());
        }
        let mut stale = change(&entries, "god", "1");
        stale.from = "5".into();
        assert!(apply(path, text, &[stale]).is_err());
    }

    #[test]
    fn toml_and_json_keep_their_quotes_and_shape() {
        let toml = "[hud]\nname = \"a # b\" # shown\nscale = 1.5\nlist = [1, 2]\non = true\n";
        let path = Path::new("a.toml");
        let entries = entries_of(path, toml);
        assert_eq!(entries.len(), 3);
        assert_eq!(entries[0].value, "a # b");
        let next = apply(
            path,
            toml,
            &[
                change(&entries, "name", "say \"hi\""),
                change(&entries, "on", "false"),
            ],
        )
        .unwrap();
        assert!(next.contains(r#"name = "say \"hi\"" # shown"#) && next.contains("on = false"));
        let json = "{\n  \"hud\": { \"on\": true, \"size\": 12, \"list\": [1, {\"a\": 2}] },\n  \"key\": \"F\\u0034\"\n}\n";
        let path = Path::new("settings.json");
        let entries = entries_of(path, json);
        let keys: Vec<_> = entries.iter().map(|e| e.key.as_str()).collect();
        assert_eq!(keys, ["on", "size", "key"]);
        assert_eq!(entries[2].value, "F4");
        assert_eq!(entries[0].section, "hud");
        let next = apply(
            path,
            json,
            &[
                change(&entries, "size", "14"),
                change(&entries, "key", "F5"),
            ],
        )
        .unwrap();
        assert_eq!(next, json.replace("12", "14").replace("F\\u0034", "F5"));
        assert!(entries_of(path, "{ broken").is_empty());
    }

    #[test]
    fn a_ports_mods_show_their_settings_and_the_first_state_comes_back() {
        let Some(root) = crate::launcher::parallel_install_tests::in_own_process(
            "DVR_TEST_MOD_CONFIG_ROOT",
            "mod_config::tests::a_ports_mods_show_their_settings_and_the_first_state_comes_back",
        ) else {
            return;
        };
        let app = root.join("port");
        let mods = app.join("mods");
        fs::create_dir_all(mods.join("scripts").join("cars")).unwrap();
        fs::create_dir_all(mods.join("Radar")).unwrap();
        fs::write(app.join("vodka.exe"), b"MZ").unwrap();
        fs::write(mods.join("ViceMenu.asi"), b"MZ").unwrap();
        fs::write(mods.join("ViceMenu.ini"), "[menu]\ngod=0\n").unwrap();
        fs::write(mods.join("Radar.asi"), b"MZ").unwrap();
        fs::write(mods.join("Radar").join("radar.toml"), "size = 3\n").unwrap();
        fs::write(mods.join("Radar").join("points.json"), "{\"a\":1}").unwrap();
        fs::write(mods.join("manifest.ini"), "id=x\n").unwrap();
        fs::write(app.join("secret.ini"), "a=1\n").unwrap();
        let port = Port::from_program(app.join("vodka.exe")).unwrap();
        let listed = list(&port);
        let names: Vec<_> = listed.iter().map(|f| f.file.as_str()).collect();
        assert_eq!(names, ["radar.toml", "ViceMenu.ini"]);
        let menu = &listed[1];
        save(&port, &menu.path, &[change(&menu.entries, "god", "7")]).unwrap();
        assert_eq!(fs::read_to_string(&menu.path).unwrap(), "[menu]\ngod=7\n");
        assert!(list(&port)[1].changed);
        assert!(save(&port, &app.join("secret.ini"), &[]).is_err());
        restore(&port, &menu.path).unwrap();
        assert_eq!(fs::read_to_string(&menu.path).unwrap(), "[menu]\ngod=0\n");
        assert!(!list(&port)[1].changed);
    }
}
