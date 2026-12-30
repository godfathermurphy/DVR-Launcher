use serde::Serialize;
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
#[cfg(test)]
use std::io::Write;

pub(crate) const PREFIX: &str = "DVR1.";
pub(crate) const MAX_CODE: usize = 64 * 1024;
pub(crate) const EXTENSION: &str = "dvrsettings";
const FORMAT: u64 = 1;
const MAX_JSON: u64 = 64 * 1024;
pub(crate) const MAX_LINES: usize = 400;
pub(crate) const MAX_MODS: usize = 40;
pub(crate) const MAX_SKIPPED: usize = 60;

pub(crate) const FAMILIES: &[&str] = &["larp", "victory", "darner", "other", "mandy"];
pub(crate) const LAUNCHERS: &[&str] = &["Whiskey", "Vodka", "Tequila", "Mandy"];
pub(crate) const VENDORS: &[&str] = &["nvidia", "amd", "intel", "apple", "other"];
pub(crate) const TIERS: &[&str] = &["4", "6", "8", "12", "16"];
pub(crate) const GOALS: &[&str] = &["picture", "balanced", "performance"];
pub(crate) const LOOKS: &[&str] = &["none", "sharp", "vivid", "cinematic", "custom"];

const BLOCKED_WORDS: &[&str] = &[
    "dlc", "owned", "ultimate", "edition", "vicepack", "path", "paths", "dir", "dirs", "folder",
    "exe", "program", "url", "link", "env", "switches", "args", "command", "script", "file",
    "files",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Group {
    Dvr,
    Own,
    Game,
    Switches,
    Look,
}

impl Group {
    pub(crate) const ALL: [Group; 5] = [
        Group::Dvr,
        Group::Own,
        Group::Game,
        Group::Switches,
        Group::Look,
    ];

    pub(crate) fn name(self) -> &'static str {
        match self {
            Group::Dvr => "dvr",
            Group::Own => "own",
            Group::Game => "game",
            Group::Switches => "switches",
            Group::Look => "look",
        }
    }

    pub(crate) fn named(name: &str) -> Option<Group> {
        Group::ALL.into_iter().find(|g| g.name() == name)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Why {
    Unknown,
    Value,
    Blocked,
    NotHere,
    Newer,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Refused {
    TooBig,
    NotCode,
    Damaged,
    Version,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub(crate) struct Made {
    pub app: String,
    pub family: String,
    pub port: String,
    pub launcher: String,
    pub vendor: String,
    pub vram: String,
    pub goal: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub(crate) struct ModNote {
    pub id: String,
    pub version: String,
    pub source: String,
    pub off: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Shared {
    pub made: Made,
    pub values: BTreeMap<Group, BTreeMap<String, String>>,
    pub implied: BTreeSet<(Group, String)>,
    pub mods: Vec<ModNote>,
    pub cars: Vec<crate::car_notes::CarNote>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct Skip {
    pub key: String,
    pub why: Why,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Decoded {
    pub shared: Shared,
    pub skipped: Vec<Skip>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Choices {
    List(Vec<String>),
    Switch,
    Range { min: f64, max: f64, step: f64 },
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Setting {
    pub group: Group,
    pub key: String,
    pub choices: Choices,
    pub now: String,
}

impl Setting {
    pub(crate) fn new(
        group: Group,
        key: &str,
        choices: Choices,
        now: impl Into<String>,
    ) -> Setting {
        Setting {
            group,
            key: key.to_owned(),
            choices,
            now: now.into(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct Line {
    pub id: String,
    pub group: Group,
    pub key: String,
    pub from: String,
    pub to: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Plan {
    pub lines: Vec<Line>,
    pub same: usize,
    pub skipped: Vec<Skip>,
}

pub(crate) fn number_text(n: f64) -> String {
    if n == 0.0 {
        return "0".to_owned();
    }
    let text = format!("{n:.2}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    text.to_owned()
}

impl Choices {
    pub(crate) fn list(items: &[&str]) -> Choices {
        Choices::List(items.iter().map(|c| (*c).to_owned()).collect())
    }

    pub(crate) fn pick(&self, value: &str) -> Option<String> {
        let value = value.trim();
        match self {
            Choices::List(list) => list.iter().find(|c| c.eq_ignore_ascii_case(value)).cloned(),
            Choices::Switch => match value.to_ascii_lowercase().as_str() {
                "on" | "true" | "1" => Some("on".to_owned()),
                "off" | "false" | "0" => Some("off".to_owned()),
                _ => None,
            },
            Choices::Range { min, max, step } => {
                let n = value.parse::<f64>().ok().filter(|n| n.is_finite())?;
                if n < min - 1e-9 || n > max + 1e-9 {
                    return None;
                }
                let snapped = ((n / step).round() * step * 100.0).round() / 100.0;
                Some(number_text(snapped.clamp(*min, *max)))
            }
        }
    }
}

pub(crate) fn blocked(key: &str) -> bool {
    let key = key.to_ascii_lowercase();
    key.contains("unlock_dlc")
        || key.contains("vice_pack")
        || key
            .split(|c: char| !c.is_ascii_alphanumeric())
            .any(|word| BLOCKED_WORDS.contains(&word))
}

pub(crate) fn clean_key(key: &str) -> bool {
    (1..=64).contains(&key.len())
        && key
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

pub(crate) fn shown(key: &str) -> String {
    key.chars()
        .take(40)
        .map(|c| {
            if c.is_ascii_graphic() || c == ' ' {
                c
            } else {
                '?'
            }
        })
        .collect()
}

pub(crate) fn clean_text(text: &str) -> Option<String> {
    let text = text.trim();
    let fine = !text.is_empty()
        && text.len() <= 48
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || " ._+-/%".contains(c));
    fine.then(|| text.to_owned())
}

fn value_text(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => clean_text(text),
        Value::Bool(on) => Some(if *on { "on" } else { "off" }.to_owned()),
        Value::Number(n) => n.as_f64().filter(|n| n.is_finite()).map(number_text),
        _ => None,
    }
}

fn one_of(value: Option<&Value>, allowed: &[&str]) -> String {
    value
        .and_then(Value::as_str)
        .and_then(|text| allowed.iter().find(|a| **a == text))
        .map(|a| (*a).to_owned())
        .unwrap_or_default()
}

pub(crate) fn port_name(text: &str) -> String {
    let kept: String = text
        .chars()
        .filter(|c| c.is_alphanumeric() || " ._-+()".contains(*c))
        .take(48)
        .collect();
    kept.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn app_version(text: &str) -> String {
    let fine = text.len() <= 24
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || ".+-".contains(c));
    if fine {
        text.to_owned()
    } else {
        String::new()
    }
}

pub(crate) fn mod_id(text: &str) -> bool {
    let b = text.as_bytes();
    (1..=120).contains(&b.len())
        && b[0].is_ascii_alphanumeric()
        && b.iter()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'-'))
}

pub(crate) fn mod_source(text: &str) -> String {
    let fine = (3..=120).contains(&text.len())
        && text.contains('/')
        && !text.starts_with('/')
        && !text.contains("..")
        && !text.contains("//")
        && text.bytes().all(|c| {
            c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'.' | b'_' | b'-' | b'/')
        });
    if fine {
        text.to_owned()
    } else {
        String::new()
    }
}

pub(crate) fn tune_key(key: &str) -> bool {
    key != "look" && key != "performance"
}

pub(crate) fn mod_version(text: &str) -> String {
    let fine = text.len() <= 32
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._+-".contains(c));
    if fine {
        text.to_owned()
    } else {
        String::new()
    }
}

pub(crate) fn base64url(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, b)| n | (u32::from(*b) << (16 - 8 * i)));
        for i in 0..=chunk.len() {
            out.push(char::from(ALPHABET[(n >> (18 - 6 * i)) as usize & 63]));
        }
    }
    out
}

pub(crate) fn from_base64url(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() * 3 / 4);
    let mut acc = 0u32;
    let mut bits = 0u32;
    for c in text.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'-' => 62,
            b'_' => 63,
            _ => return None,
        };
        acc = (acc << 6) | u32::from(v);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    (bits < 6 && acc == 0).then_some(out)
}

fn check(bytes: &[u8]) -> String {
    base64url(&blake3::hash(bytes).as_bytes()[..6])
}

#[cfg(test)]
fn pack(bytes: &[u8]) -> zip::result::ZipResult<Vec<u8>> {
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .last_modified_time(zip::DateTime::default());
    zip.start_file("s", options)?;
    zip.write_all(bytes)?;
    Ok(zip.finish()?.into_inner())
}

fn unpack(bytes: &[u8]) -> Result<Vec<u8>, Refused> {
    let mut zip =
        zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|_| Refused::Damaged)?;
    if zip.len() != 1 {
        return Err(Refused::Damaged);
    }
    let entry = zip.by_index(0).map_err(|_| Refused::Damaged)?;
    let mut out = Vec::new();
    entry
        .take(MAX_JSON + 1)
        .read_to_end(&mut out)
        .map_err(|_| Refused::Damaged)?;
    if out.len() as u64 > MAX_JSON {
        return Err(Refused::TooBig);
    }
    Ok(out)
}

pub(crate) fn to_json(shared: &Shared) -> Value {
    let mut out = Map::new();
    out.insert("v".into(), Value::from(FORMAT));
    let made = &shared.made;
    for (key, value) in [
        ("app", &made.app),
        ("family", &made.family),
        ("port", &made.port),
        ("launcher", &made.launcher),
        ("vendor", &made.vendor),
        ("vram", &made.vram),
        ("goal", &made.goal),
    ] {
        if !value.is_empty() {
            out.insert(key.into(), Value::from(value.as_str()));
        }
    }
    for (group, entries) in &shared.values {
        if entries.is_empty() {
            continue;
        }
        let mut map = Map::new();
        for (key, value) in entries {
            let json = match group {
                Group::Switches => Value::Bool(value == "on"),
                Group::Look if tune_key(key) => value
                    .parse::<f64>()
                    .ok()
                    .and_then(serde_json::Number::from_f64)
                    .map_or_else(|| Value::from(value.as_str()), Value::Number),
                _ => Value::from(value.as_str()),
            };
            map.insert(key.clone(), json);
        }
        out.insert(group.name().into(), Value::Object(map));
    }
    if !shared.mods.is_empty() {
        let mods = shared
            .mods
            .iter()
            .map(|m| {
                let mut item = vec![
                    Value::from(m.id.as_str()),
                    Value::from(m.version.as_str()),
                    Value::from(m.source.as_str()),
                ];
                if m.off {
                    item.push(Value::Bool(true));
                }
                Value::Array(item)
            })
            .collect();
        out.insert("mods".into(), Value::Array(mods));
    }
    if !shared.cars.is_empty() {
        out.insert("cars".into(), crate::car_notes::to_json(&shared.cars));
    }
    Value::Object(out)
}

pub(crate) fn encode(shared: &Shared) -> Result<String, Refused> {
    crate::share_code::encode(shared)
}

#[cfg(test)]
pub(crate) fn encode_old(shared: &Shared) -> Result<String, String> {
    let text = serde_json::to_vec(&to_json(shared)).map_err(|e| e.to_string())?;
    let packed = pack(&text).map_err(|e| e.to_string())?;
    Ok(format!("{PREFIX}{}.{}", base64url(&packed), check(&packed)))
}

fn token(text: &str) -> Result<&str, Refused> {
    for (at, _) in text.match_indices("DVR") {
        let rest = &text[at + 3..];
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
        if digits == 0 || digits > 3 || rest.as_bytes().get(digits) != Some(&b'.') {
            continue;
        }
        if &rest[..digits] != "1" {
            return Err(Refused::Version);
        }
        let body = &rest[digits + 1..];
        let len = body
            .bytes()
            .take_while(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
            .count();
        return Ok(&body[..len]);
    }
    Err(Refused::NotCode)
}

pub(crate) fn decode(text: &str) -> Result<Decoded, Refused> {
    if text.len() > MAX_CODE {
        return Err(Refused::TooBig);
    }
    match crate::share_code::read(text) {
        Some(Ok(read)) => return Ok(read),
        Some(Err(why)) if !text.contains(PREFIX) => return Err(why),
        _ => {}
    }
    let token = token(text)?;
    let (payload, sum) = token.rsplit_once('.').ok_or(Refused::Damaged)?;
    if payload.is_empty() || payload.contains('.') {
        return Err(Refused::Damaged);
    }
    let bytes = from_base64url(payload).ok_or(Refused::Damaged)?;
    if check(&bytes) != sum {
        return Err(Refused::Damaged);
    }
    let json = unpack(&bytes)?;
    let value: Value = serde_json::from_slice(&json).map_err(|_| Refused::Damaged)?;
    let object = value.as_object().ok_or(Refused::Damaged)?;
    match object.get("v").and_then(Value::as_u64) {
        Some(FORMAT) => Ok(read(object)),
        Some(_) => Err(Refused::Version),
        None => Err(Refused::Damaged),
    }
}

pub(crate) fn read(object: &Map<String, Value>) -> Decoded {
    let made = Made {
        app: object
            .get("app")
            .and_then(Value::as_str)
            .map(app_version)
            .unwrap_or_default(),
        family: one_of(object.get("family"), FAMILIES),
        port: object
            .get("port")
            .and_then(Value::as_str)
            .map(port_name)
            .unwrap_or_default(),
        launcher: one_of(object.get("launcher"), LAUNCHERS),
        vendor: one_of(object.get("vendor"), VENDORS),
        vram: one_of(object.get("vram"), TIERS),
        goal: one_of(object.get("goal"), GOALS),
    };
    let mut shared = Shared {
        made,
        ..Shared::default()
    };
    let mut skipped = Vec::new();
    let mut lines = 0usize;
    for (name, value) in object {
        match name.as_str() {
            "v" | "app" | "family" | "port" | "launcher" | "vendor" | "vram" | "goal" | "kind"
            | "from" | "at" | "added" => {}
            "mods" => shared.mods = read_mods(value, &mut skipped),
            "cars" => match crate::car_notes::from_json(value) {
                Some(cars) => shared.cars = cars,
                None => skipped.push(Skip {
                    key: "cars".into(),
                    why: Why::Value,
                }),
            },
            other => match Group::named(other) {
                Some(group) => {
                    let Some(entries) = value.as_object() else {
                        skipped.push(Skip {
                            key: group.name().to_owned(),
                            why: Why::Value,
                        });
                        continue;
                    };
                    for (key, value) in entries {
                        if lines >= MAX_LINES {
                            break;
                        }
                        lines += 1;
                        let label = format!("{}.{}", group.name(), shown(key));
                        let why = if !clean_key(key) {
                            Some(Why::Unknown)
                        } else if blocked(key) {
                            Some(Why::Blocked)
                        } else {
                            None
                        };
                        let text = match group {
                            Group::Switches => value
                                .as_bool()
                                .map(|on| if on { "on" } else { "off" }.to_owned()),
                            _ => value_text(value),
                        };
                        match (why, text) {
                            (Some(why), _) => skipped.push(Skip { key: label, why }),
                            (None, None) => skipped.push(Skip {
                                key: label,
                                why: Why::Value,
                            }),
                            (None, Some(text)) => {
                                shared
                                    .values
                                    .entry(group)
                                    .or_default()
                                    .insert(key.clone(), text);
                            }
                        }
                    }
                }
                None => skipped.push(Skip {
                    key: shown(other),
                    why: if blocked(other) {
                        Why::Blocked
                    } else {
                        Why::Unknown
                    },
                }),
            },
        }
    }
    skipped.truncate(MAX_SKIPPED);
    Decoded { shared, skipped }
}

fn read_mods(value: &Value, skipped: &mut Vec<Skip>) -> Vec<ModNote> {
    let Some(list) = value.as_array() else {
        skipped.push(Skip {
            key: "mods".into(),
            why: Why::Value,
        });
        return Vec::new();
    };
    let mut out: Vec<ModNote> = Vec::new();
    for item in list.iter().take(MAX_MODS) {
        let pair = item.as_array().map(Vec::as_slice).unwrap_or_default();
        let id = pair.first().and_then(Value::as_str).unwrap_or_default();
        if !mod_id(id) || blocked(id) {
            skipped.push(Skip {
                key: format!("mods.{}", shown(id)),
                why: if blocked(id) {
                    Why::Blocked
                } else {
                    Why::Value
                },
            });
            continue;
        }
        if out.iter().any(|m| m.id == id) {
            continue;
        }
        let version = pair
            .get(1)
            .and_then(Value::as_str)
            .map(mod_version)
            .unwrap_or_default();
        let source = pair
            .get(2)
            .and_then(Value::as_str)
            .map(mod_source)
            .unwrap_or_default();
        let off = pair.get(3).and_then(Value::as_bool).unwrap_or(false);
        out.push(ModNote {
            id: id.to_owned(),
            version,
            source,
            off,
        });
    }
    out
}

fn same(a: &str, b: &str) -> bool {
    match (a.parse::<f64>(), b.parse::<f64>()) {
        (Ok(x), Ok(y)) if x.is_finite() && y.is_finite() => (x - y).abs() < 1e-6,
        _ => a.eq_ignore_ascii_case(b),
    }
}

pub(crate) fn plan(shared: &Shared, here: &[Setting]) -> Plan {
    let mut plan = Plan::default();
    let look = shared
        .values
        .get(&Group::Look)
        .and_then(|look| look.get("look"))
        .map(String::as_str);
    for (group, entries) in &shared.values {
        let local: Vec<&Setting> = here.iter().filter(|s| s.group == *group).collect();
        for (key, value) in entries {
            let id = format!("{}.{key}", group.name());
            let implied = shared.implied.contains(&(*group, key.clone()));
            let mut skip = |why| {
                if implied {
                    return;
                }
                plan.skipped.push(Skip {
                    key: id.clone(),
                    why,
                })
            };
            if blocked(key) {
                skip(Why::Blocked);
                continue;
            }
            if local.is_empty() {
                skip(Why::NotHere);
                continue;
            }
            if *group == Group::Look && tune_key(key) && look != Some("custom") {
                skip(Why::Value);
                continue;
            }
            let Some(setting) = local.iter().find(|s| s.key == *key).or_else(|| {
                let name = crate::share_code::current(*group, key);
                local
                    .iter()
                    .find(|s| crate::share_code::current(*group, &s.key) == name)
            }) else {
                skip(Why::Unknown);
                continue;
            };
            let Some(to) = setting.choices.pick(value) else {
                skip(Why::Value);
                continue;
            };
            let now = setting
                .choices
                .pick(&setting.now)
                .unwrap_or_else(|| setting.now.clone());
            if same(&now, &to) {
                plan.same += 1;
            } else {
                plan.lines.push(Line {
                    id: format!("{}.{}", group.name(), setting.key),
                    group: *group,
                    key: setting.key.clone(),
                    from: setting.now.clone(),
                    to,
                });
            }
        }
    }
    plan
}

pub(crate) fn with_now(mut choices: Vec<String>, now: &str) -> Choices {
    let now = now.trim();
    if clean_text(now).is_some() && !choices.iter().any(|c| c.eq_ignore_ascii_case(now)) {
        choices.push(now.to_owned());
    }
    Choices::List(choices)
}

pub(crate) fn narrow(shared: &Shared, keep: impl Fn(Group) -> bool, mods: &[String]) -> Shared {
    let mut values = BTreeMap::new();
    for (group, entries) in &shared.values {
        if !keep(*group) {
            continue;
        }
        let kept: BTreeMap<String, String> = entries
            .iter()
            .filter(|(key, _)| !blocked(key))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        if !kept.is_empty() {
            values.insert(*group, kept);
        }
    }
    Shared {
        made: shared.made.clone(),
        implied: shared
            .implied
            .iter()
            .filter(|(group, _)| values.contains_key(group))
            .cloned()
            .collect(),
        values,
        mods: shared
            .mods
            .iter()
            .filter(|m| mods.contains(&m.id))
            .cloned()
            .collect(),
        cars: shared.cars.clone(),
    }
}

pub(crate) fn for_launcher(mut shared: Shared, launcher: &str) -> Shared {
    if shared.made.launcher != launcher {
        let left = std::mem::take(&mut shared.implied);
        for (group, key) in left {
            if group != Group::Own {
                shared.implied.insert((group, key));
            } else if let Some(entries) = shared.values.get_mut(&group) {
                entries.remove(&key);
            }
        }
    }
    shared
}

pub(crate) fn with_cars(mut shared: Shared, cars: &[String]) -> Shared {
    shared.cars.retain(|c| cars.contains(&c.car));
    shared
}

pub(crate) fn export(made: Made, here: &[Setting], mods: Vec<ModNote>) -> Shared {
    let mut values: BTreeMap<Group, BTreeMap<String, String>> = BTreeMap::new();
    let look = here
        .iter()
        .find(|s| s.group == Group::Look && s.key == "look")
        .map(|s| s.now.as_str());
    for s in here {
        if blocked(&s.key) {
            continue;
        }
        if s.group == Group::Look && tune_key(&s.key) && look != Some("custom") {
            continue;
        }
        if let Some(value) = s.choices.pick(&s.now) {
            values
                .entry(s.group)
                .or_default()
                .insert(s.key.clone(), value);
        }
    }
    let mut kept: Vec<ModNote> = Vec::new();
    for m in mods {
        if mod_id(&m.id) && !blocked(&m.id) && !kept.iter().any(|k| k.id == m.id) {
            kept.push(ModNote {
                version: mod_version(&m.version),
                source: mod_source(&m.source),
                off: m.off,
                id: m.id,
            });
        }
    }
    kept.truncate(MAX_MODS);
    Shared {
        made,
        values,
        implied: BTreeSet::new(),
        mods: kept,
        cars: Vec::new(),
    }
}

pub(crate) struct PortSwitch {
    pub id: &'static str,
    pub key: &'static str,
    pub on: &'static str,
    pub off: &'static str,
    pub fallback: bool,
    pub beside: bool,
}

const fn port_switch(
    id: &'static str,
    key: &'static str,
    on: &'static str,
    off: &'static str,
    fallback: bool,
    beside: bool,
) -> PortSwitch {
    PortSwitch {
        id,
        key,
        on,
        off,
        fallback,
        beside,
    }
}

pub(crate) const PORT_SWITCHES: &[PortSwitch] = &[
    port_switch("rt", "LARP_RT", "hardware", "off", true, false),
    port_switch("ultrawide", "LARP_ULTRAWIDE", "1", "0", false, false),
    port_switch("weather", "LARP_WEATHER_FIX", "1", "", false, false),
    port_switch("vsync", "LARP_VSYNC", "1", "", false, false),
    port_switch("tearing", "LARP_NO_TEARING", "", "1", true, false),
    port_switch("async", "LARP_ASYNC_COMPUTE", "", "0", true, false),
    port_switch("roads", "LARP_DSTORAGE_WORKERS", "6", "", false, true),
    port_switch("roads", "LEONIDA_DSTORAGE_WORKERS", "6", "", false, true),
];

pub(crate) fn port_switch_for(id: &str, prefix: &str) -> Option<&'static PortSwitch> {
    PORT_SWITCHES
        .iter()
        .find(|s| s.id == id && s.key.starts_with(prefix))
}

fn switch_lines(text: &str) -> impl Iterator<Item = &str> {
    text.split('\n')
        .map(|line| line.strip_suffix('\r').unwrap_or(line))
        .filter(|line| !line.trim().is_empty())
}

fn named_line<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let at = line.find('=').filter(|at| *at > 0)?;
    (line[..at].trim() == key).then(|| line[at + 1..].trim())
}

pub(crate) fn switch_on(text: Option<&str>, s: &PortSwitch) -> bool {
    let value = switch_lines(text.unwrap_or_default()).find_map(|line| named_line(line, s.key));
    match value {
        None | Some("") => s.fallback,
        Some(v) if v.eq_ignore_ascii_case(s.on) => true,
        Some(v) if v.eq_ignore_ascii_case(s.off) => false,
        Some(_) => s.fallback,
    }
}

fn with_port_switch(text: Option<&str>, s: &PortSwitch, on: bool) -> Option<String> {
    let mut kept: Vec<String> = switch_lines(text.unwrap_or_default())
        .filter(|line| named_line(line, s.key).is_none())
        .map(str::to_owned)
        .collect();
    let value = if on { s.on } else { s.off };
    if on != s.fallback && !value.is_empty() {
        kept.push(format!("{}={value}", s.key));
    }
    (!kept.is_empty()).then(|| kept.join("\n"))
}

fn in_effect(text: &str) -> Vec<String> {
    let mut last: BTreeMap<String, String> = BTreeMap::new();
    for line in switch_lines(text) {
        match line.find('=').filter(|at| *at > 0) {
            Some(at) => {
                let key = line[..at].trim().to_owned();
                let value = format!("{key}={}", line[at + 1..].trim());
                last.insert(key, value);
            }
            None => {
                let key = line.trim().to_owned();
                last.insert(key.clone(), key);
            }
        }
    }
    let mut out: Vec<String> = last.into_values().collect();
    out.sort();
    out
}

pub(crate) fn same_switches(a: &str, b: &str) -> bool {
    in_effect(a) == in_effect(b)
}

pub(crate) fn port_switches_value(
    current: Option<&str>,
    global: &str,
    s: &PortSwitch,
    on: bool,
) -> Option<String> {
    let next = with_port_switch(Some(current.unwrap_or(global)), s, on).unwrap_or_default();
    (!same_switches(&next, global)).then_some(next)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn here() -> Vec<Setting> {
        vec![
            Setting::new(
                Group::Game,
                "resolution",
                Choices::list(&["default", "1920x1080", "2560x1440"]),
                "1920x1080",
            ),
            Setting::new(
                Group::Game,
                "upscaler_mode",
                Choices::list(&["default", "quality", "balanced", "performance"]),
                "default",
            ),
            Setting::new(
                Group::Game,
                "taa",
                Choices::list(&["default", "0", "1", "2"]),
                "1",
            ),
            Setting::new(
                Group::Dvr,
                "console",
                Choices::list(&["series-s", "series-x"]),
                "series-s",
            ),
            Setting::new(Group::Dvr, "skip_intro", Choices::Switch, "on"),
            Setting::new(Group::Switches, "vsync", Choices::Switch, "off"),
            Setting::new(Group::Look, "look", Choices::list(LOOKS), "custom"),
            Setting::new(Group::Look, "performance", Choices::Switch, "on"),
            Setting::new(
                Group::Look,
                "sharpness",
                Choices::Range {
                    min: 0.0,
                    max: 1.0,
                    step: 0.05,
                },
                "0.3",
            ),
        ]
    }

    fn made() -> Made {
        Made {
            app: "0.1.19".into(),
            family: "larp".into(),
            port: "LarpCity".into(),
            launcher: String::new(),
            vendor: "nvidia".into(),
            vram: "8".into(),
            goal: String::new(),
        }
    }

    fn codes(shared: &Shared) -> [String; 2] {
        [encode(shared).unwrap(), encode_old(shared).unwrap()]
    }

    fn code_of(json: &str) -> String {
        let packed = pack(json.as_bytes()).unwrap();
        format!("{PREFIX}{}.{}", base64url(&packed), check(&packed))
    }

    #[test]
    fn base64url_round_trips_every_length() {
        for len in 0..40usize {
            let bytes: Vec<u8> = (0..len).map(|i| (i * 37 + 11) as u8).collect();
            let text = base64url(&bytes);
            assert!(!text.contains('=') && !text.contains('+') && !text.contains('/'));
            assert_eq!(from_base64url(&text), Some(bytes));
        }
        assert_eq!(base64url(b"hello"), "aGVsbG8");
        assert_eq!(from_base64url("aGVsbG8!"), None);
        assert_eq!(from_base64url("a"), None);
    }

    #[test]
    fn a_code_made_here_changes_nothing_here() {
        let mods = vec![
            ModNote {
                id: "kerosene".into(),
                version: "v1.4.0".into(),
                source: "github.com/acdevkit/kerosene".into(),
                off: true,
            },
            ModNote {
                id: "kerosene".into(),
                version: "v9".into(),
                source: String::new(),
                off: false,
            },
        ];
        let shared = export(made(), &here(), mods);
        assert_eq!(shared.mods.len(), 1);
        let code = encode_old(&shared).unwrap();
        assert!(code.starts_with(PREFIX));
        assert!(code.len() < 600, "{}", code.len());
        let decoded = decode(&code).unwrap();
        assert_eq!(decoded.shared, shared);
        assert!(decoded.skipped.is_empty());
        let plan = plan(&decoded.shared, &here());
        assert!(plan.lines.is_empty(), "{:?}", plan.lines);
        assert!(plan.skipped.is_empty(), "{:?}", plan.skipped);
        assert_eq!(plan.same, 9);
        assert_eq!(shared.values[&Group::Game]["upscaler_mode"], "default");
    }

    #[test]
    fn a_setting_left_on_default_goes_back_to_default_on_the_other_pc() {
        for code in codes(&export(made(), &here(), Vec::new())) {
            let mut theirs = here();
            theirs[1].now = "quality".into();
            let plan = plan(&decode(&code).unwrap().shared, &theirs);
            let lines: Vec<(&str, &str, &str)> = plan
                .lines
                .iter()
                .map(|l| (l.id.as_str(), l.from.as_str(), l.to.as_str()))
                .collect();
            assert_eq!(lines, vec![("game.upscaler_mode", "quality", "default")]);
        }
    }

    #[test]
    fn what_a_port_leaves_on_default_is_not_forced_on_another_launcher() {
        let own = |weather: &str, vsync: &str| {
            vec![
                Setting::new(Group::Own, "weather_fix", Choices::Switch, weather),
                Setting::new(Group::Own, "vsync", Choices::Switch, vsync),
            ]
        };
        let mut vodka = made();
        vodka.launcher = "Vodka".into();
        vodka.port = "Vodka".into();
        let code = encode(&export(vodka, &own("off", "on"), Vec::new())).unwrap();
        let lines = |launcher: &str| -> Vec<String> {
            let shared = for_launcher(decode(&code).unwrap().shared, launcher);
            plan(&shared, &own("on", "off"))
                .lines
                .into_iter()
                .map(|l| l.id)
                .collect()
        };
        assert_eq!(lines("Vodka"), ["own.vsync", "own.weather_fix"]);
        assert_eq!(lines("Mandy"), ["own.vsync"]);
    }

    #[test]
    fn a_value_outside_the_list_still_goes_into_the_code() {
        let mut mine = here();
        mine[0].choices = with_now(vec!["default".into(), "1920x1080".into()], "3440x1440");
        mine[0].now = "3440x1440".into();
        let shared = export(made(), &mine, Vec::new());
        assert_eq!(shared.values[&Group::Game]["resolution"], "3440x1440");
        for code in codes(&shared) {
            let back = decode(&code).unwrap().shared;
            let same = plan(&back, &mine);
            assert!(same.lines.is_empty(), "{:?}", same.lines);
            let other = plan(&back, &here());
            assert!(other.skipped.contains(&Skip {
                key: "game.resolution".into(),
                why: Why::Value,
            }));
        }
        assert_eq!(
            with_now(vec!["a".into()], "C:\\x\\a.exe"),
            Choices::List(vec!["a".into()])
        );
        assert_eq!(
            with_now(vec!["Uncap".into()], "uncap"),
            Choices::List(vec!["Uncap".into()])
        );
    }

    #[test]
    fn a_code_is_found_inside_a_pasted_message() {
        for code in codes(&export(made(), &here(), Vec::new())) {
            let message = format!("my settings: {code} enjoy");
            assert!(decode(&message).is_ok());
            assert!(decode(&format!("\n  {code}\r\n")).is_ok());
        }
    }

    #[test]
    fn a_friends_code_shows_from_and_to_for_each_change() {
        let mut friend = here();
        friend[0].now = "2560x1440".into();
        friend[3].now = "series-x".into();
        friend[5].now = "on".into();
        friend[8].now = "0.55".into();
        for code in codes(&export(made(), &friend, Vec::new())) {
            let plan = plan(&decode(&code).unwrap().shared, &here());
            let lines: Vec<(&str, &str, &str)> = plan
                .lines
                .iter()
                .map(|l| (l.id.as_str(), l.from.as_str(), l.to.as_str()))
                .collect();
            assert_eq!(
                lines,
                vec![
                    ("dvr.console", "series-s", "series-x"),
                    ("game.resolution", "1920x1080", "2560x1440"),
                    ("switches.vsync", "off", "on"),
                    ("look.sharpness", "0.3", "0.55"),
                ]
            );
        }
    }

    #[test]
    fn a_code_from_another_family_maps_only_the_shared_keys() {
        let victory = vec![
            Setting::new(
                Group::Dvr,
                "console",
                Choices::list(&["series-s", "series-x"]),
                "series-x",
            ),
            Setting::new(Group::Dvr, "fullscreen", Choices::Switch, "off"),
        ];
        let [short, long] = codes(&export(made(), &here(), Vec::new()));
        let quiet = plan(&decode(&short).unwrap().shared, &victory);
        let plan = plan(&decode(&long).unwrap().shared, &victory);
        assert_eq!(plan.lines.len(), 1);
        assert_eq!(plan.lines[0].id, "dvr.console");
        assert_eq!(plan.lines[0].to, "series-s");
        assert_eq!(quiet.lines, plan.lines);
        assert!(quiet.skipped.contains(&Skip {
            key: "game.resolution".into(),
            why: Why::NotHere,
        }));
        assert!(!quiet.skipped.iter().any(|s| s.key == "dvr.skip_intro"));
        let skipped: Vec<(&str, Why)> = plan
            .skipped
            .iter()
            .map(|s| (s.key.as_str(), s.why))
            .collect();
        assert!(skipped.contains(&("dvr.skip_intro", Why::Unknown)));
        assert!(skipped.contains(&("game.resolution", Why::NotHere)));
        assert!(skipped.contains(&("switches.vsync", Why::NotHere)));
        assert!(skipped.contains(&("look.look", Why::NotHere)));
    }

    #[test]
    fn damaged_oversized_and_unknown_version_codes_are_refused() {
        let code = encode_old(&export(made(), &here(), Vec::new())).unwrap();
        assert_eq!(decode("hello there"), Err(Refused::NotCode));
        assert_eq!(decode(&"A".repeat(MAX_CODE + 1)), Err(Refused::TooBig));
        assert_eq!(
            decode(&code.replace("DVR1.", "DVR3.")),
            Err(Refused::Version)
        );
        assert_eq!(decode(&code[..code.len() - 9]), Err(Refused::Damaged));
        let (body, sum) = code.rsplit_once('.').unwrap();
        let mut bytes = from_base64url(&body[PREFIX.len()..]).unwrap();
        let at = bytes.len() / 2;
        bytes[at] ^= 0x20;
        assert_eq!(
            decode(&format!("{PREFIX}{}.{sum}", base64url(&bytes))),
            Err(Refused::Damaged)
        );
        assert_eq!(decode(&code_of("{\"v\":7}")), Err(Refused::Version));
        assert_eq!(decode(&code_of("{\"game\":{}}")), Err(Refused::Damaged));
        assert_eq!(decode(&code_of("[1,2]")), Err(Refused::Damaged));
        assert_eq!(decode(&code_of("not json")), Err(Refused::Damaged));
        let big = format!("{{\"v\":1,\"port\":\"{}\"}}", "x".repeat(70 * 1024));
        assert_eq!(decode(&code_of(&big)), Err(Refused::TooBig));
    }

    #[test]
    fn unknown_keys_and_values_outside_the_choices_are_skipped() {
        let code = code_of(
            r#"{"v":1,"port":"Vodka\u202e evil","vendor":"nvidia","vram":"999","extra":1,
            "game":{"resolution":"7680x4320","taa":"2","no_such_key":"on","Bad Key":"1","upscaler_mode":"C:\\x\\a.exe"},
            "dvr":{"skip_intro":"maybe","console":"series-x"},
            "switches":{"vsync":"on","nonsense":true},
            "look":{"look":"custom","sharpness":4.0},
            "mods":[["kerosene","1.2","github.com/acdevkit/kerosene"],["../evil","1"],["lib-github-com-a-b","v2 beta","https://evil.example/x.exe"]]}"#,
        );
        let decoded = decode(&code).unwrap();
        assert_eq!(decoded.shared.made.port, "Vodka evil");
        assert_eq!(decoded.shared.made.vram, "");
        let keys: Vec<(&str, Why)> = decoded
            .skipped
            .iter()
            .map(|s| (s.key.as_str(), s.why))
            .collect();
        assert!(keys.contains(&("extra", Why::Unknown)));
        assert!(keys.contains(&("game.Bad Key", Why::Unknown)));
        assert!(keys.contains(&("game.upscaler_mode", Why::Value)));
        assert!(keys.contains(&("switches.vsync", Why::Value)));
        assert!(keys.contains(&("mods.../evil", Why::Value)));
        let plan = plan(&decoded.shared, &here());
        let ids: Vec<&str> = plan.lines.iter().map(|l| l.id.as_str()).collect();
        assert_eq!(ids, vec!["dvr.console", "game.taa"]);
        let skipped: Vec<(&str, Why)> = plan
            .skipped
            .iter()
            .map(|s| (s.key.as_str(), s.why))
            .collect();
        assert!(skipped.contains(&("game.resolution", Why::Value)));
        assert!(skipped.contains(&("game.no_such_key", Why::Unknown)));
        assert!(skipped.contains(&("dvr.skip_intro", Why::Value)));
        assert!(skipped.contains(&("look.sharpness", Why::Value)));
        assert_eq!(
            decoded.shared.mods,
            vec![
                ModNote {
                    id: "kerosene".into(),
                    version: "1.2".into(),
                    source: "github.com/acdevkit/kerosene".into(),
                    off: false,
                },
                ModNote {
                    id: "lib-github-com-a-b".into(),
                    version: String::new(),
                    source: String::new(),
                    off: false,
                },
            ]
        );
    }

    #[test]
    fn paid_unlocks_never_get_into_a_code_or_out_of_one() {
        for key in [
            "unlock_dlc",
            "whiskey_unlock_dlc",
            "ultimate_edition",
            "owned",
            "larp_owned",
            "vice_pack",
            "extra_switches",
            "game_path",
            "exe",
        ] {
            assert!(blocked(key), "{key}");
        }
        for key in [
            "directional_shadow_quality",
            "mfg_unlocker",
            "texture_distance_all",
            "frame_generation",
            "disable_native_mods",
            "hdr_paper_white",
        ] {
            assert!(!blocked(key), "{key}");
        }
        let mut mine = here();
        mine.push(Setting::new(
            Group::Own,
            "unlock_dlc",
            Choices::Switch,
            "on",
        ));
        mine.push(Setting::new(
            Group::Game,
            "larp_owned",
            Choices::Switch,
            "on",
        ));
        mine.push(Setting::new(
            Group::Own,
            "ultimate_edition",
            Choices::Switch,
            "on",
        ));
        for code in codes(&export(made(), &mine, Vec::new())) {
            let decoded = decode(&code).unwrap();
            let all: Vec<&String> = decoded
                .shared
                .values
                .values()
                .flat_map(BTreeMap::keys)
                .collect();
            assert!(all.iter().all(|k| !blocked(k)), "{all:?}");
        }
        let forged = code_of(
            r#"{"v":1,"own":{"unlock_dlc":true,"ultimate_edition":"on"},"game":{"larp_owned":"1"},"WHISKEY_UNLOCK_DLC":"1","dvr":{"extra_switches":"LARP_OWNED=1"}}"#,
        );
        let decoded = decode(&forged).unwrap();
        assert!(decoded.shared.values.values().all(BTreeMap::is_empty));
        assert!(decoded.skipped.iter().all(|s| s.why == Why::Blocked));
        assert_eq!(decoded.skipped.len(), 5);
        let plan = plan(&decoded.shared, &mine);
        assert!(plan.lines.is_empty());
    }

    #[test]
    fn a_snapshot_keeps_defaults_and_narrows_into_a_code() {
        let all = export(made(), &here(), Vec::new());
        assert_eq!(all.values[&Group::Game]["upscaler_mode"], "default");
        let back = read(to_json(&all).as_object().unwrap());
        assert_eq!(back.shared, all);
        assert!(back.skipped.is_empty());
        let mut changed = here();
        changed[1].now = "quality".into();
        let plan = plan(&all, &changed);
        assert_eq!(plan.lines.len(), 1);
        assert_eq!(plan.lines[0].to, "default");
        let only = narrow(&all, |g| g == Group::Game, &[]);
        assert_eq!(only.values.len(), 1);
        assert_eq!(only.values[&Group::Game]["upscaler_mode"], "default");
        assert_eq!(only.values[&Group::Game].len(), 3);
    }

    #[test]
    fn numbers_snap_to_the_slider_steps() {
        let range = Choices::Range {
            min: -0.5,
            max: 0.5,
            step: 0.05,
        };
        assert_eq!(range.pick("0.123"), Some("0.1".into()));
        assert_eq!(range.pick("-0.5"), Some("-0.5".into()));
        assert_eq!(range.pick("0"), Some("0".into()));
        assert_eq!(range.pick("0.6"), None);
        assert_eq!(range.pick("NaN"), None);
        assert_eq!(range.pick("inf"), None);
        assert_eq!(Choices::Switch.pick("true"), Some("on".into()));
        assert_eq!(Choices::Switch.pick("yes"), None);
        assert_eq!(
            Choices::list(&["Uncap", "60"]).pick("uncap"),
            Some("Uncap".into())
        );
    }

    #[test]
    fn port_switches_follow_the_options_screen_table() {
        let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("src")
            .join("dvr")
            .join("port-options.ts");
        let text = std::fs::read_to_string(file).unwrap();
        let field = |line: &str, name: &str| -> Option<String> {
            let rest = &line[line.find(&format!("{name}: "))? + name.len() + 2..];
            let end = rest.find([',', ' ', '}']).unwrap_or(rest.len());
            Some(rest[..end].trim_matches('"').to_owned())
        };
        let mut seen: Vec<String> = Vec::new();
        for line in text
            .lines()
            .filter(|l| l.trim_start().starts_with("{ id: "))
        {
            let id = field(line, "id").unwrap();
            seen.push(id.clone());
            let key = field(line, "key").unwrap();
            let Some(s) = PORT_SWITCHES.iter().find(|s| s.id == id && s.key == key) else {
                assert_eq!(id, "fastStart", "{id} is missing from the shared switches");
                continue;
            };
            assert_eq!(field(line, "on").as_deref(), Some(s.on), "{id}");
            assert_eq!(field(line, "off").as_deref(), Some(s.off), "{id}");
            assert_eq!(
                field(line, "fallback").as_deref(),
                Some(if s.fallback { "true" } else { "false" }),
                "{id}"
            );
            assert_eq!(
                field(line, "beside").as_deref() == Some("true"),
                s.beside,
                "{id}"
            );
        }
        for s in PORT_SWITCHES {
            assert!(
                seen.iter().any(|id| id == s.id),
                "{} is not on the screen",
                s.id
            );
        }
    }

    #[test]
    fn port_switches_match_the_options_screen() {
        let by = |id: &str| port_switch_for(id, "LARP_").unwrap();
        assert_eq!(
            port_switch_for("roads", "LEONIDA_").map(|s| s.key),
            Some("LEONIDA_DSTORAGE_WORKERS")
        );
        assert!(port_switch_for("rt", "LEONIDA_").is_none());
        assert!(switch_on(None, by("rt")));
        assert!(!switch_on(None, by("ultrawide")));
        assert!(switch_on(None, by("tearing")));
        assert!(!switch_on(Some("LARP_RT=off"), by("rt")));
        assert!(!switch_on(Some("LARP_NO_TEARING=1"), by("tearing")));
        let global = "LARP_VSYNC=1\nLARP_DLSS_INT8=1";
        assert!(switch_on(Some(global), by("vsync")));
        assert_eq!(
            port_switches_value(None, global, by("rt"), false).as_deref(),
            Some("LARP_VSYNC=1\nLARP_DLSS_INT8=1\nLARP_RT=off")
        );
        assert_eq!(
            port_switches_value(None, global, by("vsync"), false).as_deref(),
            Some("LARP_DLSS_INT8=1")
        );
        assert_eq!(
            port_switches_value(Some("LARP_DLSS_INT8=1"), global, by("vsync"), true),
            None
        );
        assert_eq!(port_switches_value(None, "", by("vsync"), false), None);
        assert_eq!(
            port_switches_value(None, "LARP_VSYNC=1", by("vsync"), false).as_deref(),
            Some("")
        );
        assert!(!switch_on(None, by("roads")));
        assert!(switch_on(Some("LARP_DSTORAGE_WORKERS=6"), by("roads")));
        assert_eq!(
            PORT_SWITCHES
                .iter()
                .filter(|s| s.beside)
                .map(|s| s.id)
                .collect::<Vec<_>>(),
            vec!["roads", "roads"]
        );
    }

    #[test]
    fn a_hosts_cars_go_by_name_and_page_and_are_picked_one_by_one() {
        let car = |car: &str, name: &str, link: &str| crate::car_notes::CarNote {
            car: car.into(),
            name: name.into(),
            latin: String::new(),
            link: link.into(),
        };
        let mut shared = export(made(), &here(), Vec::new());
        shared.cars = vec![
            car("adder", "لمبرقيني", "https://e.com/sian"),
            car("comet", "", ""),
        ];
        for code in codes(&shared) {
            let back = decode(&code).unwrap();
            assert_eq!(back.shared.cars, shared.cars);
            assert!(back.skipped.is_empty(), "{:?}", back.skipped);
        }
        let kept = narrow(&shared, |_| true, &[]);
        assert_eq!(kept.cars.len(), 2);
        let one = with_cars(kept, &["comet".to_owned()]);
        assert_eq!(one.cars, [car("comet", "", "")]);
        assert!(with_cars(shared, &[]).cars.is_empty());
        let odd = decode(&code_of(
            r#"{"v":1,"cars":[["../x","a","",""],["bati","b","","javascript:x"],["bati","B","","https://e.com/b"]]}"#,
        ))
        .unwrap();
        assert_eq!(odd.shared.cars, [car("bati", "B", "https://e.com/b")]);
        let broken = decode(&code_of(r#"{"v":1,"cars":{"adder":"x"}}"#)).unwrap();
        assert!(broken.shared.cars.is_empty());
        assert_eq!(broken.skipped[0].key, "cars");
        assert_eq!(broken.skipped[0].why, Why::Value);
    }
}
