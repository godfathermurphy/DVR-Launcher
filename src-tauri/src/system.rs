use serde::Serialize;

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub(crate) struct SystemInfo {
    pub gpus: Vec<Gpu>,
    pub ram_gb: Option<f64>,
    pub cpu: Option<String>,
    pub cpu_cores: Option<u32>,
    #[serde(default)]
    pub translated: bool,
    #[serde(default)]
    pub commit_limit_gb: Option<f64>,
    #[serde(default)]
    pub commit_used_gb: Option<f64>,
    #[serde(skip)]
    pub os_build: Option<u32>,
    #[serde(skip)]
    pub drivers: Vec<(String, String)>,
    #[serde(default)]
    pub os_version: Option<String>,
    #[serde(default)]
    pub graphics: Option<crate::platform::GraphicsFeatures>,
    #[serde(default)]
    pub hardware: Hardware,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub(crate) struct Hardware {
    pub memory: Option<Memory>,
    pub cpu_physical: Option<u32>,
    pub cpu_mhz: Option<u32>,
    pub disks: Vec<Disk>,
    pub screen: Option<Screen>,
    pub board: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub(crate) struct Memory {
    pub kind: Option<String>,
    pub speed_mhz: Option<u32>,
    pub configured_mhz: Option<u32>,
    pub rated_mhz: Option<u32>,
    pub sticks: u32,
    pub channels: Option<u32>,
    pub mixed: bool,
    pub makers: Vec<String>,
    pub parts: Vec<String>,
}

pub(crate) fn rated_speed(part: &str) -> Option<u32> {
    let digits: Vec<char> = part.chars().collect();
    let mut best = None;
    let mut i = 0;
    while i < digits.len() {
        if digits[i].is_ascii_digit() {
            let start = i;
            while i < digits.len() && digits[i].is_ascii_digit() {
                i += 1;
            }
            if i - start == 4 {
                let n: u32 = digits[start..i]
                    .iter()
                    .collect::<String>()
                    .parse()
                    .unwrap_or(0);
                if (2133..=9600).contains(&n) && n % 100 != 1 {
                    best = Some(best.map_or(n, |b: u32| b.max(n)));
                }
            }
        } else {
            i += 1;
        }
    }
    best
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Disk {
    pub name: String,
    pub kind: String,
    pub size_gb: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Screen {
    pub width: u32,
    pub height: u32,
    pub hz: Option<u32>,
}

pub(crate) fn memory_kind(code: u32) -> Option<&'static str> {
    match code {
        20 => Some("DDR"),
        21 => Some("DDR2"),
        24 => Some("DDR3"),
        26 => Some("DDR4"),
        27 | 28 => Some("LPDDR"),
        29 => Some("LPDDR3"),
        30 => Some("LPDDR4"),
        34 => Some("DDR5"),
        35 => Some("LPDDR5"),
        _ => None,
    }
}

pub(crate) fn memory_maker(raw: &str) -> Option<String> {
    let raw = raw.trim();
    if raw.is_empty() || raw.eq_ignore_ascii_case("unknown") || raw.chars().all(|c| c == '0') {
        return None;
    }
    let code = raw.to_ascii_uppercase();
    let known = [
        ("CE00", "Samsung"),
        ("80CE", "Samsung"),
        ("AD00", "SK hynix"),
        ("80AD", "SK hynix"),
        ("2C00", "Micron"),
        ("802C", "Micron"),
        ("859B", "Crucial"),
        ("029E", "Corsair"),
        ("04CD", "G.Skill"),
        ("0198", "Kingston"),
        ("04CB", "ADATA"),
        ("8551", "Qimonda"),
        ("0783", "Transcend"),
        ("01F4", "Transcend"),
        ("0B2A", "TeamGroup"),
        ("04EF", "TeamGroup"),
        ("0A9A", "Patriot"),
        ("0502", "Patriot"),
    ];
    if let Some((_, name)) = known.iter().find(|(c, _)| code.starts_with(c)) {
        return Some((*name).to_owned());
    }
    Some(raw.to_owned())
}

fn channels_of(slots: &[String], sticks: u32) -> Option<u32> {
    let mut seen: Vec<String> = Vec::new();
    let mut add = |key: String| {
        if !seen.contains(&key) {
            seen.push(key);
        }
    };
    for slot in slots {
        let upper = slot.to_ascii_uppercase();
        if let Some(at) = upper.find("CHANNEL") {
            let rest = upper[at + 7..].trim_start_matches(['-', '_', ' ']);
            if let Some(letter) = rest.chars().next() {
                add(format!("C{letter}"));
                continue;
            }
        }
        if let Some(at) = upper.find("CONTROLLER") {
            if let Some(n) = upper[at + 10..].chars().next().filter(char::is_ascii_digit) {
                add(format!("K{n}"));
                continue;
            }
        }
        if let Some(at) = upper.find("DIMM") {
            let rest = upper[at + 4..].trim_start_matches(['-', '_', ' ']);
            if let Some(letter) = rest.chars().next().filter(char::is_ascii_alphabetic) {
                add(format!("D{letter}"));
            }
        }
    }
    match (seen.len(), sticks) {
        (n, _) if n > 0 => Some(n as u32),
        (_, 1) => Some(1),
        _ => None,
    }
}

fn disk_kind(media: &str, bus: &str) -> String {
    let bus = bus.trim();
    let media = media.trim();
    if bus.eq_ignore_ascii_case("NVMe") {
        "NVMe SSD".into()
    } else if media.eq_ignore_ascii_case("SSD") {
        "SSD".into()
    } else if media.eq_ignore_ascii_case("HDD") {
        "HDD".into()
    } else if bus.eq_ignore_ascii_case("USB") {
        "USB".into()
    } else {
        "Unknown".into()
    }
}

pub(crate) fn parse_hardware(v: &serde_json::Value) -> Hardware {
    let list = |v: &serde_json::Value| -> Vec<serde_json::Value> {
        match v {
            serde_json::Value::Array(items) => items.clone(),
            serde_json::Value::Null => Vec::new(),
            other => vec![other.clone()],
        }
    };
    let number = |v: &serde_json::Value| {
        v.as_f64()
            .or_else(|| v.as_str().and_then(|s| s.trim().parse().ok()))
    };
    let whole = |v: &serde_json::Value| number(v).filter(|n| *n > 0.0).map(|n| n.round() as u32);
    let sticks = list(&v["mem"]);
    let memory = (!sticks.is_empty()).then(|| {
        let mut makers: Vec<String> = Vec::new();
        let mut parts: Vec<String> = Vec::new();
        let mut slots: Vec<String> = Vec::new();
        for stick in &sticks {
            if let Some(m) = stick["maker"].as_str().and_then(memory_maker) {
                if !makers.contains(&m) {
                    makers.push(m);
                }
            }
            if let Some(p) = stick["part"]
                .as_str()
                .map(str::trim)
                .filter(|p| !p.is_empty())
            {
                if !parts.iter().any(|x| x == p) {
                    parts.push(p.to_owned());
                }
            }
            if let Some(slot) = stick["slot"].as_str() {
                slots.push(slot.to_owned());
            }
        }
        let kind = sticks
            .iter()
            .filter_map(|s| whole(&s["kind"]))
            .find_map(memory_kind)
            .map(str::to_owned);
        let speed_mhz = sticks.iter().filter_map(|s| whole(&s["speed"])).min();
        let configured_mhz = sticks.iter().filter_map(|s| whole(&s["clock"])).min();
        let count = sticks.len() as u32;
        let rated: Vec<u32> = parts.iter().filter_map(|p| rated_speed(p)).collect();
        Memory {
            kind,
            speed_mhz,
            configured_mhz,
            rated_mhz: rated.iter().copied().min(),
            mixed: parts.len() > 1,
            sticks: count,
            channels: channels_of(&slots, count),
            makers,
            parts,
        }
    });
    let disks = list(&v["disks"])
        .iter()
        .filter_map(|d| {
            let name = d["name"].as_str()?.trim();
            (!name.is_empty()).then(|| Disk {
                name: name.to_owned(),
                kind: disk_kind(
                    d["media"].as_str().unwrap_or(""),
                    d["bus"].as_str().unwrap_or(""),
                ),
                size_gb: number(&d["size"])
                    .filter(|b| *b > 0.0)
                    .map(|b| (b / 1e9).round()),
            })
        })
        .collect();
    let screen = match (whole(&v["screen"]["w"]), whole(&v["screen"]["h"])) {
        (Some(width), Some(height)) => Some(Screen {
            width,
            height,
            hz: whole(&v["screen"]["hz"]),
        }),
        _ => None,
    };
    Hardware {
        memory,
        cpu_physical: whole(&v["physical"]),
        cpu_mhz: whole(&v["mhz"]),
        disks,
        screen,
        board: v["board"]
            .as_str()
            .map(str::trim)
            .filter(|s| {
                !s.is_empty()
                    && !s.eq_ignore_ascii_case("to be filled by o.e.m. to be filled by o.e.m.")
            })
            .map(str::to_owned),
    }
}

#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn registry_number(raw: &[u8]) -> Option<u64> {
    let value = match raw.len() {
        8.. => u64::from_le_bytes(raw[..8].try_into().ok()?),
        4..=7 => u64::from(u32::from_le_bytes(raw[..4].try_into().ok()?)),
        _ => return None,
    };
    (value > 0).then_some(value)
}

#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn core_counts(raw: &[u8]) -> (Option<u32>, Option<u32>) {
    let word = |at: usize| {
        raw.get(at..at + 2)
            .map(|b| u16::from_le_bytes([b[0], b[1]]))
    };
    let dword = |at: usize| {
        raw.get(at..at + 4)
            .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    };
    let (mut physical, mut logical, mut at) = (0u32, 0u32, 0usize);
    while let (Some(kind), Some(size)) = (dword(at), dword(at + 4)) {
        let size = size as usize;
        if size < 8 || at + size > raw.len() {
            break;
        }
        if kind == 0 {
            physical += 1;
            let groups = word(at + 30).unwrap_or(0) as usize;
            let width = std::mem::size_of::<usize>();
            for group in 0..groups {
                let mask = at + 32 + group * (width + 8);
                if mask + width <= at + size {
                    let bits = raw[mask..mask + width]
                        .iter()
                        .rev()
                        .fold(0u64, |all, byte| (all << 8) | u64::from(*byte));
                    logical += bits.count_ones();
                }
            }
        }
        at += size;
    }
    (
        (physical > 0).then_some(physical),
        (logical > 0).then_some(logical),
    )
}

#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn smbios(raw: &[u8]) -> serde_json::Value {
    use serde_json::{json, Value};
    let Some(declared) = raw
        .get(4..8)
        .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    else {
        return Value::Null;
    };
    let table = &raw[8..(8 + declared as usize).min(raw.len())];
    let (mut mem, mut board, mut cores, mut mhz) = (Vec::new(), Value::Null, 0u32, None);
    let mut at = 0usize;
    while at + 4 <= table.len() {
        let (kind, len) = (table[at], table[at + 1] as usize);
        if len < 4 || at + len > table.len() {
            break;
        }
        let formatted = &table[at..at + len];
        let mut pos = at + len;
        let mut strings: Vec<String> = Vec::new();
        loop {
            let Some(n) = table
                .get(pos..)
                .and_then(|rest| rest.iter().position(|&b| b == 0))
            else {
                pos = table.len();
                break;
            };
            if n == 0 {
                pos += if strings.is_empty() { 2 } else { 1 };
                break;
            }
            strings.push(
                String::from_utf8_lossy(&table[pos..pos + n])
                    .trim()
                    .to_owned(),
            );
            pos += n + 1;
        }
        let byte = |o: usize| formatted.get(o).copied();
        let word = |o: usize| {
            formatted
                .get(o..o + 2)
                .map(|b| u16::from_le_bytes([b[0], b[1]]))
        };
        let dword = |o: usize| {
            formatted
                .get(o..o + 4)
                .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        };
        let text = |o: usize| {
            byte(o)
                .filter(|i| *i > 0)
                .and_then(|i| strings.get(i as usize - 1))
                .filter(|s| !s.is_empty())
                .cloned()
        };
        match kind {
            2 => {
                let name = format!(
                    "{} {}",
                    text(4).unwrap_or_default(),
                    text(5).unwrap_or_default()
                );
                if !name.trim().is_empty() {
                    board = Value::from(name.trim());
                }
            }
            4 => {
                let count = match byte(0x23) {
                    Some(0xFF) => word(0x2A).map(u32::from),
                    other => other.map(u32::from),
                };
                cores += count.unwrap_or(0);
                if let Some(speed) = word(0x14).filter(|s| *s > 0) {
                    mhz = Some(mhz.map_or(u32::from(speed), |m: u32| m.max(u32::from(speed))));
                }
            }
            17 if word(0x0C).is_some_and(|size| size != 0) => {
                let speed = match word(0x15) {
                    Some(0xFFFF) => dword(0x54),
                    other => other.map(u32::from),
                };
                let clock = match word(0x20) {
                    Some(0xFFFF) => dword(0x58),
                    other => other.map(u32::from),
                };
                mem.push(json!({
                    "maker": text(0x17).unwrap_or_default(),
                    "part": text(0x1A).unwrap_or_default(),
                    "speed": speed.unwrap_or(0),
                    "clock": clock.unwrap_or(0),
                    "kind": byte(0x12).unwrap_or(0),
                    "slot": text(0x10).unwrap_or_default(),
                }));
            }
            127 => break,
            _ => {}
        }
        at = pos;
    }
    json!({
        "mem": mem,
        "board": board,
        "physical": (cores > 0).then_some(cores),
        "mhz": mhz,
    })
}

#[cfg_attr(not(windows), allow(dead_code))]
fn bus_name(code: u32) -> &'static str {
    match code {
        1 => "SCSI",
        2 => "ATAPI",
        3 => "ATA",
        4 => "1394",
        5 => "SSA",
        6 => "Fibre Channel",
        7 => "USB",
        8 => "RAID",
        9 => "iSCSI",
        10 => "SAS",
        11 => "SATA",
        12 => "SD",
        13 => "MMC",
        14 => "Virtual",
        15 => "File Backed Virtual",
        16 => "Storage Spaces",
        17 => "NVMe",
        18 => "SCM",
        19 => "UFS",
        _ => "Unknown",
    }
}

#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn disk_from_descriptor(
    raw: &[u8],
    seek_penalty: Option<bool>,
) -> Option<serde_json::Value> {
    let dword = |at: usize| {
        raw.get(at..at + 4)
            .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    };
    let text = |at: usize| {
        let offset = dword(at).filter(|o| *o > 0)? as usize;
        let rest = raw.get(offset..)?;
        let end = rest.iter().position(|&b| b == 0).unwrap_or(rest.len());
        let value = String::from_utf8_lossy(&rest[..end]).trim().to_owned();
        (!value.is_empty()).then_some(value)
    };
    let product = text(16)?;
    let vendor = text(12).filter(|v| {
        !["ATA", "NVME"].contains(&v.to_ascii_uppercase().as_str())
            && !product
                .to_ascii_uppercase()
                .starts_with(&v.to_ascii_uppercase())
    });
    let name = match vendor {
        Some(vendor) => format!("{vendor} {product}"),
        None => product,
    };
    let media = match seek_penalty {
        Some(false) => "SSD",
        Some(true) => "HDD",
        None => "Unspecified",
    };
    Some(serde_json::json!({
        "name": name,
        "media": media,
        "bus": bus_name(dword(28).unwrap_or(0)),
        "size": serde_json::Value::Null,
    }))
}

#[cfg_attr(not(windows), allow(dead_code))]
const REPORT_KEYS: [&str; 13] = [
    "gpus",
    "drivers",
    "ram",
    "cpu",
    "cpu_cores",
    "build",
    "version",
    "mem",
    "physical",
    "mhz",
    "disks",
    "screen",
    "board",
];

#[cfg_attr(not(windows), allow(dead_code))]
fn empty(value: &serde_json::Value) -> bool {
    match value {
        serde_json::Value::Null => true,
        serde_json::Value::String(s) => s.trim().is_empty(),
        serde_json::Value::Array(items) => items.is_empty(),
        serde_json::Value::Object(map) => map.is_empty(),
        serde_json::Value::Number(n) => n.as_f64().is_none_or(|n| n <= 0.0),
        serde_json::Value::Bool(_) => false,
    }
}

#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn report_gaps(report: &serde_json::Value) -> Vec<&'static str> {
    REPORT_KEYS
        .iter()
        .copied()
        .filter(|key| empty(&report[*key]))
        .collect()
}

#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn fill_gaps(
    mut report: serde_json::Value,
    other: Option<serde_json::Value>,
) -> serde_json::Value {
    let (Some(map), Some(serde_json::Value::Object(other))) = (report.as_object_mut(), other)
    else {
        return report;
    };
    for (key, value) in other {
        if map.get(&key).is_none_or(empty) && !empty(&value) {
            map.insert(key, value);
        }
    }
    report
}

impl SystemInfo {
    pub(crate) fn driver_of(&self, name: &str) -> Option<String> {
        self.drivers
            .iter()
            .find(|(card, _)| card == name)
            .map(|(_, version)| version.clone())
    }
}

pub(crate) const COMMIT_MARGIN_GB: f64 = 4.0;

pub(crate) fn commit_short(limit_gb: f64, peak_gb: f64) -> bool {
    limit_gb < peak_gb + COMMIT_MARGIN_GB
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Gpu {
    pub name: String,
    pub vendor: Vendor,
    pub vram_gb: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub(crate) enum Vendor {
    #[serde(rename = "NVIDIA")]
    Nvidia,
    #[serde(rename = "AMD")]
    Amd,
    Intel,
    Apple,
    Other,
}

pub(crate) fn vendor(name: &str) -> Vendor {
    let lower = name.to_lowercase();
    let words: Vec<&str> = lower
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    let has = |list: &[&str]| words.iter().any(|w| list.contains(w));
    if has(&[
        "nvidia", "geforce", "rtx", "gtx", "quadro", "tesla", "titan",
    ]) {
        Vendor::Nvidia
    } else if has(&["amd", "radeon", "ati"]) {
        Vendor::Amd
    } else if has(&["intel", "arc", "iris", "uhd", "hd"]) {
        Vendor::Intel
    } else if has(&["apple"]) {
        Vendor::Apple
    } else {
        Vendor::Other
    }
}

const GIB: f64 = 1024.0 * 1024.0 * 1024.0;

pub(crate) fn ram_gb(bytes: f64) -> Option<f64> {
    (bytes.is_finite() && bytes > 0.0).then(|| (bytes / GIB).round().max(1.0))
}

pub(crate) fn vram_gb(bytes: f64) -> Option<f64> {
    if !bytes.is_finite() || bytes <= 0.0 {
        return None;
    }
    let gb = bytes / GIB;
    let whole = gb.round();
    if whole >= 1.0 && (gb - whole).abs() < 0.1 {
        Some(whole)
    } else {
        Some(((gb * 10.0).round() / 10.0).max(0.1))
    }
}

fn not_a_card(name: &str) -> bool {
    let l = name.to_lowercase();
    [
        "virtual",
        "indirect display",
        "remote display",
        "basic display",
        "basic render",
        "hyper-v",
        "mirror driver",
        "paravirtual",
    ]
    .iter()
    .any(|w| l.contains(w))
}

fn cards(names: &[String], adapters: &[(String, f64)]) -> Vec<Gpu> {
    let key = |s: &str| s.trim().to_lowercase();
    let mut gpus: Vec<Gpu> = names
        .iter()
        .map(|n| n.trim())
        .filter(|n| !n.is_empty() && !not_a_card(n))
        .map(|name| {
            let bytes = adapters
                .iter()
                .find(|(desc, _)| key(desc) == key(name))
                .map(|a| a.1);
            Gpu {
                name: name.to_owned(),
                vendor: vendor(name),
                vram_gb: bytes.and_then(vram_gb),
            }
        })
        .collect();
    sort_main_first(&mut gpus);
    gpus
}

pub(crate) fn is_integrated(gpu: &Gpu) -> bool {
    let lower = gpu.name.to_lowercase();
    if lower.contains("graphics card 0x") {
        return false;
    }
    let words: Vec<&str> = lower
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    let has = |list: &[&str]| words.iter().any(|w| list.contains(w));
    match gpu.vendor {
        Vendor::Intel => {
            let model = words.iter().any(|w| {
                let b = w.as_bytes();
                b.len() == 4 && matches!(b[0], b'a' | b'b') && b[1..].iter().all(u8::is_ascii_digit)
            });
            !(has(&["arc"]) && model)
        }
        Vendor::Amd => {
            let card = has(&[
                "rx", "pro", "vii", "fury", "nano", "instinct", "frontier", "firepro",
            ]) || (has(&["vega"]) && has(&["56", "64"]));
            !card && (has(&["graphics"]) || has(&["vega"]))
        }
        _ => false,
    }
}

fn vendor_rank(vendor: Vendor) -> u8 {
    match vendor {
        Vendor::Nvidia => 0,
        Vendor::Amd => 1,
        Vendor::Intel => 2,
        Vendor::Apple => 3,
        Vendor::Other => 4,
    }
}

pub(crate) fn sort_main_first(gpus: &mut [Gpu]) {
    gpus.sort_by(main_order);
}

fn main_order(a: &Gpu, b: &Gpu) -> std::cmp::Ordering {
    is_integrated(a)
        .cmp(&is_integrated(b))
        .then(
            b.vram_gb
                .unwrap_or(0.0)
                .total_cmp(&a.vram_gb.unwrap_or(0.0)),
        )
        .then(vendor_rank(a.vendor).cmp(&vendor_rank(b.vendor)))
}

fn vendor_of_id(id: u32, name: &str) -> Vendor {
    match id {
        0x10de => Vendor::Nvidia,
        0x1002 | 0x1022 => Vendor::Amd,
        0x8086 => Vendor::Intel,
        0x106b => Vendor::Apple,
        _ => vendor(name),
    }
}

pub(crate) fn merge_cards(gpus: &mut Vec<Gpu>, found: &[(String, u32, u64)]) {
    let key = |s: &str| {
        s.split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase()
    };
    for (name, id, bytes) in found {
        if name.trim().is_empty() || not_a_card(name) {
            continue;
        }
        let kind = vendor_of_id(*id, name);
        let memory = vram_gb(*bytes as f64);
        let by_name = gpus.iter().position(|g| key(&g.name) == key(name));
        let by_vendor = || {
            let same: Vec<usize> = gpus
                .iter()
                .enumerate()
                .filter(|(_, g)| g.vendor == kind && g.vram_gb.is_none())
                .map(|(i, _)| i)
                .collect();
            (same.len() == 1).then(|| same[0])
        };
        match by_name.or_else(by_vendor) {
            Some(at) => {
                let gpu = &mut gpus[at];
                if gpu.vram_gb.is_none_or(|gb| gb <= 0.0) {
                    gpu.vram_gb = memory;
                }
                if gpu.vendor == Vendor::Other {
                    gpu.vendor = kind;
                }
            }
            None => gpus.push(Gpu {
                name: name.trim().to_owned(),
                vendor: kind,
                vram_gb: memory,
            }),
        }
    }
}

#[test]
fn the_cards_directx_lists_fill_what_the_scan_missed() {
    let nv = || {
        (
            "NVIDIA GeForce RTX 3060".to_string(),
            0x10de,
            12_884_901_888u64,
        )
    };
    let mut none: Vec<Gpu> = Vec::new();
    merge_cards(&mut none, &[nv()]);
    assert_eq!(none.len(), 1);
    assert_eq!(none[0].vendor, Vendor::Nvidia);
    assert_eq!(none[0].vram_gb, Some(12.0));
    let mut named = vec![Gpu {
        name: "NVIDIA GeForce RTX 3060".into(),
        vendor: Vendor::Nvidia,
        vram_gb: None,
    }];
    merge_cards(&mut named, &[nv()]);
    assert_eq!(named.len(), 1);
    assert_eq!(named[0].vram_gb, Some(12.0));
    let mut other_name = vec![Gpu {
        name: "NVIDIA GeForce RTX 3060 Laptop GPU".into(),
        vendor: Vendor::Nvidia,
        vram_gb: None,
    }];
    merge_cards(&mut other_name, &[nv()]);
    assert_eq!(other_name.len(), 1);
    assert_eq!(other_name[0].vram_gb, Some(12.0));
    let mut kept = vec![Gpu {
        name: "NVIDIA GeForce RTX 3060".into(),
        vendor: Vendor::Nvidia,
        vram_gb: Some(12.0),
    }];
    merge_cards(
        &mut kept,
        &[
            ("Microsoft Basic Render Driver".into(), 0x1414, 0),
            ("NVIDIA GeForce RTX 3060".into(), 0x10de, 8_589_934_592),
        ],
    );
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].vram_gb, Some(12.0));
}

pub(crate) fn card_vram_now() -> Option<f64> {
    let mut gpus = Vec::new();
    let found: Vec<(String, u32, u64)> = std::panic::catch_unwind(crate::platform::cards)
        .unwrap_or_default()
        .into_iter()
        .map(|card| (card.name, card.vendor_id, card.memory))
        .collect();
    merge_cards(&mut gpus, &found);
    main_gpu(&gpus).and_then(|gpu| gpu.vram_gb)
}

pub(crate) fn main_gpu(gpus: &[Gpu]) -> Option<&Gpu> {
    gpus.iter().min_by(|a, b| main_order(a, b))
}

pub(crate) fn detect() -> SystemInfo {
    let found: Vec<(String, u32, u64)> = std::panic::catch_unwind(crate::platform::cards)
        .unwrap_or_default()
        .into_iter()
        .map(|card| (card.name, card.vendor_id, card.memory))
        .collect();
    let names: Vec<String> = found.iter().map(|card| card.0.clone()).collect();
    let mut info = std::panic::catch_unwind(|| detect_inner(&names)).unwrap_or_default();
    merge_cards(&mut info.gpus, &found);
    sort_main_first(&mut info.gpus);
    if let Some(charge) = crate::platform::commit_charge() {
        info.commit_limit_gb = Some(charge.limit_gb);
        info.commit_used_gb = Some(charge.used_gb);
    }
    let mut graphics =
        std::panic::catch_unwind(crate::platform::graphics_features).unwrap_or_default();
    graphics.windows_build = cfg!(windows)
        .then(|| {
            info.os_build
                .or_else(|| windows_build(info.os_version.as_deref()?))
        })
        .flatten();
    info.graphics = Some(graphics);
    info
}

pub(crate) fn windows_build(version: &str) -> Option<u32> {
    version
        .split('.')
        .nth(2)?
        .trim()
        .parse()
        .ok()
        .filter(|n| *n > 0)
}

#[cfg(windows)]
fn detect_inner(cards: &[String]) -> SystemInfo {
    windows::detect(cards)
}

#[cfg(target_os = "macos")]
fn detect_inner(_cards: &[String]) -> SystemInfo {
    macos::detect()
}

#[cfg(target_os = "macos")]
const UNIFIED_SHARE: f64 = 0.7;

#[cfg(target_os = "macos")]
fn unified_budget(ram_gb: Option<f64>) -> Option<f64> {
    let ram = ram_gb?;
    Some(((ram * UNIFIED_SHARE * 2.0).round() / 2.0).max(1.0))
}

#[cfg(all(not(windows), not(target_os = "macos")))]
fn detect_inner(_cards: &[String]) -> SystemInfo {
    let ram_gb = std::fs::read_to_string("/proc/meminfo")
        .ok()
        .and_then(|text| meminfo_bytes(&text))
        .and_then(ram_gb);
    let (cpu, cpu_cores) = std::fs::read_to_string("/proc/cpuinfo")
        .map(|text| parse_cpuinfo(&text))
        .unwrap_or((None, None));
    let gpus = linux_gpus(
        std::path::Path::new("/sys/bus/pci/devices"),
        pci_ids().as_deref(),
    );
    let read = |path: &str| {
        std::fs::read_to_string(path)
            .ok()
            .map(|text| text.trim().to_owned())
            .filter(|text| !text.is_empty())
    };
    let drivers: Vec<(String, String)> = read("/sys/module/nvidia/version")
        .map(|version| {
            gpus.iter()
                .filter(|gpu| gpu.vendor == Vendor::Nvidia)
                .map(|gpu| (gpu.name.clone(), version.clone()))
                .collect()
        })
        .unwrap_or_default();
    SystemInfo {
        gpus,
        ram_gb,
        cpu,
        cpu_cores,
        translated: false,
        commit_limit_gb: None,
        commit_used_gb: None,
        os_build: None,
        drivers,
        os_version: read("/proc/sys/kernel/osrelease"),
        graphics: None,
        hardware: Hardware::default(),
    }
}

#[cfg_attr(any(windows, target_os = "macos"), allow(dead_code))]
fn parse_cpuinfo(text: &str) -> (Option<String>, Option<u32>) {
    let name = text
        .lines()
        .find(|l| l.starts_with("model name"))
        .and_then(|l| l.split_once(':'))
        .map(|(_, value)| value.trim().to_owned())
        .filter(|value| !value.is_empty());
    let threads = text.lines().filter(|l| l.starts_with("processor")).count();
    (name, u32::try_from(threads).ok().filter(|n| *n > 0))
}

#[cfg_attr(any(windows, target_os = "macos"), allow(dead_code))]
fn linux_gpus(bus: &std::path::Path, pci_ids: Option<&str>) -> Vec<Gpu> {
    let read = |path: std::path::PathBuf| std::fs::read_to_string(path).ok();
    let mut gpus: Vec<Gpu> = std::fs::read_dir(bus)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let dir = entry.path();
            let class = read(dir.join("class"))?;
            if !class.trim().starts_with("0x03") {
                return None;
            }
            let vendor_id = read(dir.join("vendor"))?;
            let maker = match vendor_id.trim() {
                "0x10de" => "NVIDIA",
                "0x1002" => "AMD",
                "0x8086" => "Intel",
                _ => "Other",
            };
            let device = read(dir.join("device")).unwrap_or_default();
            let name = pci_ids
                .and_then(|ids| pci_model(ids, vendor_id.trim(), device.trim()))
                .map(|model| match maker {
                    "Other" => model,
                    _ => format!("{maker} {model}"),
                })
                .unwrap_or_else(|| format!("{maker} graphics card {}", device.trim()));
            let vram_gb = read(dir.join("mem_info_vram_total"))
                .and_then(|bytes| bytes.trim().parse::<f64>().ok())
                .and_then(vram_gb);
            Some(Gpu {
                vendor: vendor(&name),
                name,
                vram_gb,
            })
        })
        .collect();
    sort_main_first(&mut gpus);
    gpus
}

#[cfg_attr(any(windows, target_os = "macos"), allow(dead_code))]
fn pci_model(ids: &str, vendor_id: &str, device_id: &str) -> Option<String> {
    let hex = |id: &str| id.trim().trim_start_matches("0x").to_ascii_lowercase();
    let (vendor_id, device_id) = (hex(vendor_id), hex(device_id));
    let mut in_vendor = false;
    for line in ids.lines() {
        if line.starts_with('#') || line.trim().is_empty() {
            continue;
        }
        if !line.starts_with('\t') {
            if in_vendor {
                return None;
            }
            in_vendor = line
                .split_whitespace()
                .next()
                .is_some_and(|id| id.eq_ignore_ascii_case(&vendor_id));
            continue;
        }
        if !in_vendor || line.starts_with("\t\t") {
            continue;
        }
        let (id, name) = line.trim().split_once(char::is_whitespace)?;
        if !id.eq_ignore_ascii_case(&device_id) {
            continue;
        }
        let name = name.trim();
        let model = match (name.find('['), name.rfind(']')) {
            (Some(open), Some(close)) if close > open + 1 => &name[open + 1..close],
            _ => name,
        };
        let model: String = model.trim().chars().take(96).collect();
        return (!model.is_empty()).then_some(model);
    }
    None
}

#[cfg(all(not(windows), not(target_os = "macos")))]
fn pci_ids() -> Option<String> {
    [
        "/usr/share/hwdata/pci.ids",
        "/usr/share/misc/pci.ids",
        "/usr/share/pci.ids",
    ]
    .iter()
    .find_map(|path| std::fs::read_to_string(path).ok())
}

#[cfg_attr(any(windows, target_os = "macos"), allow(dead_code))]
fn meminfo_bytes(text: &str) -> Option<f64> {
    let line = text.lines().find(|l| l.starts_with("MemTotal:"))?;
    let kb: f64 = line.split_whitespace().nth(1)?.parse().ok()?;
    Some(kb * 1024.0)
}

#[cfg_attr(not(windows), allow(dead_code))]
fn report_value(json: &str) -> Option<serde_json::Value> {
    serde_json::from_str(json.trim().trim_start_matches('\u{feff}')).ok()
}

#[cfg(test)]
fn parse_report(json: &str) -> Option<SystemInfo> {
    parse_value(&report_value(json)?)
}

#[cfg_attr(not(windows), allow(dead_code))]
fn parse_value(v: &serde_json::Value) -> Option<SystemInfo> {
    if !v.is_object() {
        return None;
    }
    let list = |v: &serde_json::Value| -> Vec<serde_json::Value> {
        match v {
            serde_json::Value::Array(items) => items.clone(),
            serde_json::Value::Null => Vec::new(),
            other => vec![other.clone()],
        }
    };
    let number = |v: &serde_json::Value| {
        v.as_f64()
            .or_else(|| v.as_str().and_then(|s| s.trim().parse().ok()))
    };
    let names: Vec<String> = list(&v["gpus"])
        .iter()
        .filter_map(|n| n.as_str().map(str::to_owned))
        .collect();
    let adapters: Vec<(String, f64)> = list(&v["adapters"])
        .iter()
        .filter_map(|a| Some((a["desc"].as_str()?.to_owned(), number(&a["bytes"])?)))
        .collect();
    let ram = number(&v["installed"])
        .filter(|b| *b > 0.0)
        .or_else(|| number(&v["ram"]));
    let cpu = v["cpu"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    let cpu_cores = number(&v["cpu_cores"])
        .filter(|n| *n >= 1.0)
        .map(|n| n.round() as u32);
    Some(SystemInfo {
        gpus: cards(&names, &adapters),
        ram_gb: ram.and_then(ram_gb),
        cpu,
        cpu_cores,
        translated: false,
        commit_limit_gb: None,
        commit_used_gb: None,
        os_build: number(&v["build"])
            .map(|n| n.round() as u32)
            .filter(|n| *n > 0),
        drivers: list(&v["drivers"])
            .iter()
            .filter_map(|d| {
                let name = d["name"].as_str()?.trim();
                let version = d["version"].as_str()?.trim();
                (!name.is_empty() && !version.is_empty())
                    .then(|| (name.to_owned(), version.to_owned()))
            })
            .collect(),
        os_version: v["version"]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned),
        graphics: None,
        hardware: parse_hardware(v),
    })
}

#[cfg(windows)]
pub(crate) mod windows {
    use super::*;
    use std::io::Read;
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    const SCRIPT: &str = r#"
$ErrorActionPreference = 'SilentlyContinue'
function Bytes($v) {
  if ($v -is [byte[]]) {
    if ($v.Length -ge 8) { return [double][BitConverter]::ToUInt64($v, 0) }
    if ($v.Length -ge 4) { return [double][BitConverter]::ToUInt32($v, 0) }
    return $null
  }
  if ($null -ne $v) { return [double]$v }
  return $null
}
$adapters = @()
foreach ($key in @(Get-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}\0*')) {
  $b = Bytes $key.'HardwareInformation.qwMemorySize'
  if ($null -eq $b) { $b = Bytes $key.'HardwareInformation.MemorySize' }
  if ($key.DriverDesc -and $b) { $adapters += [pscustomobject]@{ desc = [string]$key.DriverDesc; bytes = $b } }
}
$gpus = @(Get-CimInstance Win32_VideoController | ForEach-Object { [string]$_.Name })
$ram = [double](Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory
$installed = [double]((Get-CimInstance Win32_PhysicalMemory | Measure-Object -Property Capacity -Sum).Sum)
$cpuName = [string](Get-CimInstance Win32_Processor | Select-Object -First 1 -ExpandProperty Name)
$cores = [int]((Get-CimInstance Win32_Processor | Measure-Object -Property NumberOfLogicalProcessors -Sum).Sum)
$os = Get-CimInstance Win32_OperatingSystem
$build = [string]$os.BuildNumber
$drivers = @(Get-CimInstance Win32_VideoController | ForEach-Object { [pscustomobject]@{ name = [string]$_.Name; version = [string]$_.DriverVersion } })
$mem = @(Get-CimInstance Win32_PhysicalMemory | ForEach-Object { [pscustomobject]@{ maker = [string]$_.Manufacturer; part = [string]$_.PartNumber; speed = [int]$_.Speed; clock = [int]$_.ConfiguredClockSpeed; kind = [int]$_.SMBIOSMemoryType; slot = [string]$_.DeviceLocator } })
$proc = Get-CimInstance Win32_Processor | Select-Object -First 1
$disks = @(Get-PhysicalDisk | ForEach-Object { [pscustomobject]@{ name = [string]$_.FriendlyName; media = [string]$_.MediaType; bus = [string]$_.BusType; size = [double]$_.Size } })
$vc = Get-CimInstance Win32_VideoController | Where-Object { $_.CurrentHorizontalResolution } | Select-Object -First 1
$screen = if ($vc) { [pscustomobject]@{ w = [int]$vc.CurrentHorizontalResolution; h = [int]$vc.CurrentVerticalResolution; hz = [int]$vc.CurrentRefreshRate } } else { $null }
$bb = Get-CimInstance Win32_BaseBoard | Select-Object -First 1
$board = ("{0} {1}" -f $bb.Manufacturer, $bb.Product).Trim()
[pscustomobject]@{ gpus = $gpus; adapters = $adapters; ram = $ram; installed = $installed; cpu = $cpuName; cpu_cores = $cores; build = $build; version = [string]$os.Version; drivers = $drivers; mem = $mem; physical = [int]$proc.NumberOfCores; mhz = [int]$proc.MaxClockSpeed; disks = $disks; screen = $screen; board = $board } | ConvertTo-Json -Compress -Depth 4
"#;

    const TIMEOUT: Duration = Duration::from_secs(14);

    pub(super) fn detect(cards: &[String]) -> SystemInfo {
        let native = std::panic::catch_unwind(|| crate::platform::hardware_report(cards))
            .unwrap_or_default();
        let report = if report_gaps(&native).is_empty() {
            native
        } else {
            fill_gaps(native, run().and_then(|out| report_value(&out)))
        };
        parse_value(&report).unwrap_or_default()
    }

    pub(crate) fn powershell() -> std::path::PathBuf {
        let root = std::env::var_os("SystemRoot")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| "C:\\Windows".into());
        let full = root
            .join("System32")
            .join("WindowsPowerShell")
            .join("v1.0")
            .join("powershell.exe");
        if full.is_file() {
            full
        } else {
            "powershell.exe".into()
        }
    }

    fn run() -> Option<String> {
        let utf16: Vec<u8> = SCRIPT.encode_utf16().flat_map(u16::to_le_bytes).collect();
        let encoded = base64(&utf16);
        let mut c = Command::new(powershell());
        c.args([
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-EncodedCommand",
            encoded.as_str(),
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
        crate::hide_window(&mut c);
        let mut child = c.spawn().ok()?;
        let mut stdout = child.stdout.take()?;
        let reader = std::thread::spawn(move || {
            let mut out = String::new();
            let _ = stdout.read_to_string(&mut out);
            out
        });
        let start = Instant::now();
        loop {
            match child.try_wait() {
                Ok(Some(_)) => break,
                Ok(None) if start.elapsed() < TIMEOUT => {
                    std::thread::sleep(Duration::from_millis(50))
                }
                _ => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return None;
                }
            }
        }
        reader.join().ok()
    }

    pub(crate) fn base64(bytes: &[u8]) -> String {
        const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
        for chunk in bytes.chunks(3) {
            let n = (chunk[0] as u32) << 16
                | (*chunk.get(1).unwrap_or(&0) as u32) << 8
                | *chunk.get(2).unwrap_or(&0) as u32;
            for i in 0..4 {
                if i <= chunk.len() {
                    out.push(ABC[(n >> (18 - 6 * i) & 63) as usize] as char);
                } else {
                    out.push('=');
                }
            }
        }
        out
    }

    #[test]
    fn base64_matches_the_standard_alphabet() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }
}

#[cfg(target_os = "macos")]
mod macos {
    use super::*;
    use std::io::Read;
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    fn sysctl(key: &str) -> Option<String> {
        let out = Command::new("/usr/sbin/sysctl")
            .args(["-n", key])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .ok()?;
        out.status
            .success()
            .then(|| String::from_utf8_lossy(&out.stdout).trim().to_owned())
            .filter(|value| !value.is_empty())
    }

    fn bytes_from_text(text: &str) -> Option<f64> {
        let number: f64 = text
            .split_whitespace()
            .find(|word| word.chars().next().is_some_and(|c| c.is_ascii_digit()))?
            .trim_end_matches(|c: char| !c.is_ascii_digit())
            .parse()
            .ok()?;
        let unit = text.to_lowercase();
        let factor = if unit.contains("gb") {
            GIB
        } else if unit.contains("mb") {
            GIB / 1024.0
        } else {
            return None;
        };
        Some(number * factor)
    }

    fn parse_displays(json: &str) -> Vec<(String, Option<f64>)> {
        let Ok(value) = serde_json::from_str::<serde_json::Value>(json) else {
            return Vec::new();
        };
        let list = value["SPDisplaysDataType"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        list.iter()
            .filter_map(|entry| {
                let name = entry["sppci_model"]
                    .as_str()
                    .or_else(|| entry["_name"].as_str())?
                    .trim()
                    .to_owned();
                if name.is_empty() {
                    return None;
                }
                let memory = [
                    "spdisplays_vram",
                    "spdisplays_vram_shared",
                    "_spdisplays_vram",
                ]
                .iter()
                .find_map(|key| entry[*key].as_str().and_then(bytes_from_text));
                Some((name, memory))
            })
            .collect()
    }

    fn displays() -> Vec<(String, Option<f64>)> {
        let mut c = Command::new("/usr/sbin/system_profiler");
        c.args(["SPDisplaysDataType", "-json"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        let Ok(mut child) = c.spawn() else {
            return Vec::new();
        };
        let mut stdout = child.stdout.take().expect("piped");
        let reader = std::thread::spawn(move || {
            let mut out = String::new();
            let _ = stdout.read_to_string(&mut out);
            out
        });
        let start = Instant::now();
        loop {
            match child.try_wait() {
                Ok(Some(_)) => break,
                Ok(None) if start.elapsed() < Duration::from_secs(3) => {
                    std::thread::sleep(Duration::from_millis(50))
                }
                _ => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Vec::new();
                }
            }
        }
        reader
            .join()
            .ok()
            .map(|out| parse_displays(&out))
            .unwrap_or_default()
    }

    pub(super) fn detect() -> SystemInfo {
        let cpu = sysctl("machdep.cpu.brand_string");
        let ram = sysctl("hw.memsize")
            .and_then(|value| value.parse::<f64>().ok())
            .and_then(ram_gb);
        let translated = sysctl("sysctl.proc_translated").as_deref() == Some("1");
        let cpu_cores = sysctl("hw.logicalcpu")
            .or_else(|| sysctl("hw.ncpu"))
            .and_then(|value| value.parse::<u32>().ok())
            .filter(|n| *n >= 1);
        let gpus = match cpu.clone().filter(|chip| chip.starts_with("Apple")) {
            Some(chip) => vec![Gpu {
                name: format!("{chip} (Unified Memory)"),
                vendor: Vendor::Apple,
                vram_gb: unified_budget(ram),
            }],
            None => {
                let found: Vec<Gpu> = displays()
                    .into_iter()
                    .filter(|(name, _)| !not_a_card(name))
                    .map(|(name, bytes)| Gpu {
                        vendor: vendor(&name),
                        name,
                        vram_gb: bytes.and_then(vram_gb),
                    })
                    .collect();
                if found.is_empty() {
                    chip_gpu(&sysctl("hw.model")).into_iter().collect()
                } else {
                    found
                }
            }
        };
        SystemInfo {
            gpus,
            ram_gb: ram,
            cpu,
            cpu_cores,
            translated,
            commit_limit_gb: None,
            commit_used_gb: None,
            os_build: None,
            drivers: Vec::new(),
            os_version: sysctl("kern.osproductversion"),
            graphics: None,
            hardware: Hardware::default(),
        }
    }

    fn chip_gpu(model: &Option<String>) -> Option<Gpu> {
        let model = model.as_ref()?;
        let name = if model.starts_with("MacBookPro1") || model.starts_with("MacBookAir1") {
            "Intel integrated graphics"
        } else if model.starts_with("MacPro") || model.starts_with("iMac") {
            "Graphics"
        } else {
            "Unknown graphics"
        };
        Some(Gpu {
            name: name.to_owned(),
            vendor: Vendor::Other,
            vram_gb: None,
        })
    }

    #[test]
    fn displays_are_read_from_the_profiler_report() {
        let report = r#"{"SPDisplaysDataType":[{"sppci_model":"Apple M3 Pro","spdisplays_vram_shared":"18 GB"},
            {"_name":"Apple Paravirtual device","spdisplays_vram":"0 MB"},
            {"sppci_model":"AMD Radeon Pro 5500M","spdisplays_vram":"4 GB"}]}"#;
        let found = parse_displays(report);
        assert_eq!(found.len(), 3);
        assert_eq!(found[0].0, "Apple M3 Pro");
        assert_eq!(found[0].1, Some(18.0 * GIB));
        assert_eq!(found[2].1, Some(4.0 * GIB));
        assert!(parse_displays("not json").is_empty());
        assert!(parse_displays("{}").is_empty());
    }

    #[test]
    fn a_missing_profiler_answer_still_names_the_graphics() {
        let Some(gpu) = chip_gpu(&Some("MacBookPro16,1".to_string())) else {
            panic!("a model identifier names a card")
        };
        assert_eq!(gpu.name, "Intel integrated graphics");
        assert!(chip_gpu(&None).is_none());
    }

    #[test]
    fn the_unified_budget_is_a_share_of_memory_in_half_gigabyte_steps() {
        assert_eq!(unified_budget(Some(16.0)), Some(11.0));
        assert_eq!(unified_budget(Some(8.0)), Some(5.5));
        assert_eq!(unified_budget(Some(64.0)), Some(45.0));
        assert_eq!(unified_budget(None), None);
        assert!(unified_budget(Some(1.0)).unwrap() >= 1.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vendors_come_from_the_card_name() {
        for (name, want) in [
            ("NVIDIA GeForce RTX 4090", Vendor::Nvidia),
            ("NVIDIA RTX A4000", Vendor::Nvidia),
            ("GeForce GTX 1080 Ti", Vendor::Nvidia),
            ("Quadro P2000", Vendor::Nvidia),
            ("AMD Radeon RX 7900 XTX", Vendor::Amd),
            ("Radeon(TM) Graphics", Vendor::Amd),
            ("AMD Radeon(TM) 780M", Vendor::Amd),
            ("Intel(R) Arc(TM) A770 Graphics", Vendor::Intel),
            ("Intel(R) UHD Graphics 630", Vendor::Intel),
            ("Intel(R) Iris(R) Xe Graphics", Vendor::Intel),
            ("Apple M2 Pro", Vendor::Apple),
            ("Moore Threads MTT S80", Vendor::Other),
            ("Research Graphics", Vendor::Other),
        ] {
            assert_eq!(vendor(name), want, "{name}");
        }
    }

    #[test]
    fn gigabytes_are_rounded_for_people() {
        assert_eq!(ram_gb(34_225_520_640.0), Some(32.0));
        assert_eq!(ram_gb(17_179_869_184.0), Some(16.0));
        assert_eq!(ram_gb(0.0), None);
        assert_eq!(ram_gb(f64::NAN), None);
        assert_eq!(vram_gb(25_757_220_864.0), Some(24.0));
        assert_eq!(vram_gb(12_884_901_888.0), Some(12.0));
        assert_eq!(vram_gb(8_573_157_376.0), Some(8.0));
        assert_eq!(vram_gb(536_870_912.0), Some(0.5));
        assert_eq!(vram_gb(134_217_728.0), Some(0.1));
        assert_eq!(vram_gb(-1.0), None);
    }

    #[test]
    fn the_powershell_report_is_read_with_its_quirks() {
        let report = r#"{"gpus":["NVIDIA GeForce RTX 4070","Intel(R) UHD Graphics 770","Parsec Virtual Display Adapter"],
            "adapters":[{"desc":"Intel(R) UHD Graphics 770","bytes":134217728},{"desc":"NVIDIA GeForce RTX 4070","bytes":12884901888}],
            "ram":34225520640,"installed":34359738368,
            "cpu":"  AMD Ryzen 7 5800X 8-Core Processor  ","cpu_cores":16,
            "version":"10.0.26100","drivers":[{"name":"NVIDIA GeForce RTX 4070","version":"32.0.15.6094"},{"name":"Intel(R) UHD Graphics 770","version":""}]}"#;
        let info = parse_report(report).unwrap();
        assert_eq!(info.os_version.as_deref(), Some("10.0.26100"));
        assert_eq!(
            info.driver_of("NVIDIA GeForce RTX 4070").as_deref(),
            Some("32.0.15.6094")
        );
        assert_eq!(info.driver_of("Intel(R) UHD Graphics 770"), None);
        assert_eq!(info.ram_gb, Some(32.0));
        assert_eq!(
            info.cpu.as_deref(),
            Some("AMD Ryzen 7 5800X 8-Core Processor")
        );
        assert_eq!(info.cpu_cores, Some(16));
        assert_eq!(info.gpus.len(), 2);
        assert_eq!(
            info.gpus[0],
            Gpu {
                name: "NVIDIA GeForce RTX 4070".into(),
                vendor: Vendor::Nvidia,
                vram_gb: Some(12.0)
            }
        );
        assert_eq!(info.gpus[1].vendor, Vendor::Intel);
        let one = parse_report("\u{feff}{\"gpus\":\"AMD Radeon RX 6600\",\"adapters\":null,\"ram\":17179869184,\"installed\":0,\"cpu\":\"\",\"cpu_cores\":0}").unwrap();
        assert_eq!(
            one.gpus,
            vec![Gpu {
                name: "AMD Radeon RX 6600".into(),
                vendor: Vendor::Amd,
                vram_gb: None
            }]
        );
        assert_eq!(one.ram_gb, Some(16.0));
        assert_eq!((one.cpu, one.cpu_cores), (None, None));
        assert!(parse_report("not json").is_none());
    }

    #[test]
    fn linux_processor_and_threads_are_read_from_cpuinfo() {
        let text = "processor\t: 0\nvendor_id\t: AuthenticAMD\nmodel name\t: AMD Ryzen 7 5800X 8-Core Processor\n\nprocessor\t: 1\nmodel name\t: AMD Ryzen 7 5800X 8-Core Processor\n";
        let (name, threads) = parse_cpuinfo(text);
        assert_eq!(name.as_deref(), Some("AMD Ryzen 7 5800X 8-Core Processor"));
        assert_eq!(threads, Some(2));
        assert_eq!(parse_cpuinfo(""), (None, None));
    }

    #[test]
    fn linux_graphics_cards_come_from_the_pci_display_class() {
        let root = std::env::temp_dir().join(format!("vl-pci-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let card = |name: &str, class: &str, vendor: &str, vram: Option<&str>| {
            let dir = root.join(name);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("class"), class).unwrap();
            std::fs::write(dir.join("vendor"), vendor).unwrap();
            std::fs::write(dir.join("device"), "0x2504\n").unwrap();
            if let Some(vram) = vram {
                std::fs::write(dir.join("mem_info_vram_total"), vram).unwrap();
            }
        };
        card("0000-01-00.0", "0x030000\n", "0x10de\n", None);
        card(
            "0000-06-00.0",
            "0x030000\n",
            "0x1002\n",
            Some("17179869184\n"),
        );
        card("0000-00-1f.3", "0x040300\n", "0x8086\n", None);
        let gpus = linux_gpus(&root, None);
        assert_eq!(gpus.len(), 2, "the audio device is not a card");
        assert_eq!(gpus[0].vendor, Vendor::Amd);
        assert_eq!(gpus[0].vram_gb, Some(16.0));
        assert_eq!(gpus[1].vendor, Vendor::Nvidia);
        assert_eq!(gpus[1].vram_gb, None);
        assert_eq!(gpus[1].name, "NVIDIA graphics card 0x2504");
        let ids = "# comment\n10de  NVIDIA Corporation\n\t2504  GA106 [GeForce RTX 3060 Lite Hash Rate]\n\t\t1458 4074  subsystem\n1002  Advanced Micro Devices, Inc. [AMD/ATI]\n\t2504  Made up\n";
        let named = linux_gpus(&root, Some(ids));
        assert_eq!(named[1].name, "NVIDIA GeForce RTX 3060 Lite Hash Rate");
        assert_eq!(named[1].vendor, Vendor::Nvidia);
        assert_eq!(named[0].name, "AMD Made up");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn pci_models_come_from_the_id_list() {
        let ids = "10de  NVIDIA Corporation\n\t2786  AD104 [GeForce RTX 4070]\n\t1234  No brackets\n8086  Intel Corporation\n\t46a6  Alder Lake-P GT2 [Iris Xe Graphics]\n\t2786  Not NVIDIA\n";
        assert_eq!(
            pci_model(ids, "0x10de", "0x2786").as_deref(),
            Some("GeForce RTX 4070")
        );
        assert_eq!(
            pci_model(ids, "0x10DE", "0x1234").as_deref(),
            Some("No brackets")
        );
        assert_eq!(
            pci_model(ids, "0x8086", "0x46a6").as_deref(),
            Some("Iris Xe Graphics")
        );
        assert_eq!(
            pci_model(ids, "0x8086", "0x2786").as_deref(),
            Some("Not NVIDIA")
        );
        assert_eq!(pci_model(ids, "0x10de", "0x9999"), None);
        assert_eq!(pci_model(ids, "0x1002", "0x2786"), None);
    }

    fn gpu(name: &str, vram: Option<f64>) -> Gpu {
        Gpu {
            name: name.into(),
            vendor: vendor(name),
            vram_gb: vram,
        }
    }

    #[test]
    fn integrated_graphics_are_told_from_cards() {
        for name in [
            "Intel(R) UHD Graphics 770",
            "Intel(R) Iris(R) Xe Graphics",
            "Intel(R) Arc(TM) Graphics",
            "Intel(R) Arc(TM) 140V GPU (16GB)",
            "AMD Radeon(TM) Graphics",
            "AMD Radeon 780M Graphics",
            "AMD Radeon(TM) Vega 8 Graphics",
        ] {
            assert!(is_integrated(&gpu(name, None)), "{name}");
        }
        for name in [
            "Intel(R) Arc(TM) A770 Graphics",
            "Intel(R) Arc(TM) B580 Graphics",
            "AMD Radeon RX 6700 XT",
            "AMD Radeon RX 7900M",
            "AMD Radeon Pro W6800",
            "Radeon RX Vega 64",
            "NVIDIA GeForce RTX 4070",
            "AMD graphics card 0x73df",
            "Intel graphics card 0x56a0",
            "Apple M2 Pro (Unified Memory)",
        ] {
            assert!(!is_integrated(&gpu(name, None)), "{name}");
        }
    }

    #[test]
    fn the_main_gpu_is_the_card_with_the_most_video_memory() {
        let main = |list: &[Gpu]| main_gpu(list).map(|g| g.name.clone());
        let laptop = [
            gpu("AMD Radeon(TM) Graphics", Some(16.0)),
            gpu("NVIDIA GeForce RTX 4060 Laptop GPU", Some(8.0)),
        ];
        assert_eq!(
            main(&laptop).as_deref(),
            Some("NVIDIA GeForce RTX 4060 Laptop GPU")
        );
        let two = [
            gpu("NVIDIA GeForce RTX 3060", Some(12.0)),
            gpu("AMD Radeon RX 7900 XTX", Some(24.0)),
        ];
        assert_eq!(main(&two).as_deref(), Some("AMD Radeon RX 7900 XTX"));
        let tie = [
            gpu("Intel(R) Arc(TM) A770 Graphics", Some(16.0)),
            gpu("AMD Radeon RX 7800 XT", Some(16.0)),
            gpu("NVIDIA GeForce RTX 4060 Ti", Some(16.0)),
        ];
        assert_eq!(main(&tie).as_deref(), Some("NVIDIA GeForce RTX 4060 Ti"));
        let tie = [tie[0].clone(), tie[1].clone()];
        assert_eq!(main(&tie).as_deref(), Some("AMD Radeon RX 7800 XT"));
        let unknown = [
            gpu("NVIDIA graphics card 0x2786", None),
            gpu("AMD graphics card 0x73df", Some(12.0)),
        ];
        assert_eq!(main(&unknown).as_deref(), Some("AMD graphics card 0x73df"));
        let igpus = [
            gpu("Intel(R) UHD Graphics 630", Some(1.0)),
            gpu("AMD Radeon(TM) Graphics", Some(2.0)),
        ];
        assert_eq!(main(&igpus).as_deref(), Some("AMD Radeon(TM) Graphics"));
        assert_eq!(main(&[]), None);
        let mut sorted = laptop.to_vec();
        sort_main_first(&mut sorted);
        assert_eq!(sorted[0].name, "NVIDIA GeForce RTX 4060 Laptop GPU");
        let apple = [gpu("Apple M3 (Unified Memory)", Some(11.0))];
        assert_eq!(main(&apple).as_deref(), Some("Apple M3 (Unified Memory)"));
    }

    #[test]
    fn meminfo_total_is_read() {
        assert_eq!(
            meminfo_bytes("MemTotal:       16303428 kB\nMemFree: 1 kB\n"),
            Some(16_694_710_272.0)
        );
        assert_eq!(meminfo_bytes("nothing"), None);
    }

    #[test]
    fn serializes_as_the_window_expects() {
        let info = SystemInfo {
            gpus: vec![Gpu {
                name: "X".into(),
                vendor: Vendor::Nvidia,
                vram_gb: None,
            }],
            ram_gb: Some(16.0),
            cpu: Some("Y".into()),
            cpu_cores: Some(8),
            translated: false,
            commit_limit_gb: None,
            commit_used_gb: None,
            os_build: None,
            drivers: Vec::new(),
            os_version: None,
            graphics: Some(crate::platform::GraphicsFeatures {
                mesh_shaders: Some(true),
                upload_heaps: None,
                shader_model: Some("6.6".into()),
                windows_build: Some(22631),
            }),
            hardware: Hardware::default(),
        };
        assert_eq!(
            serde_json::to_string(&info).unwrap(),
            r#"{"gpus":[{"name":"X","vendor":"NVIDIA","vram_gb":null}],"ram_gb":16.0,"cpu":"Y","cpu_cores":8,"translated":false,"commit_limit_gb":null,"commit_used_gb":null,"os_version":null,"graphics":{"mesh_shaders":true,"upload_heaps":null,"shader_model":"6.6","windows_build":22631},"hardware":{"memory":null,"cpu_physical":null,"cpu_mhz":null,"disks":[],"screen":null,"board":null}}"#
        );
    }

    fn smbios_table() -> Vec<u8> {
        let mut table: Vec<u8> = Vec::new();
        table.extend([2, 8, 1, 0, 1, 2, 0, 0]);
        table.extend(b"ASUSTeK COMPUTER INC.\0PRIME Z690-P D4\0\0");
        let mut stick = vec![0u8; 0x28];
        stick[0] = 17;
        stick[1] = 0x28;
        stick[0x0C..0x0E].copy_from_slice(&16384u16.to_le_bytes());
        stick[0x10] = 1;
        stick[0x11] = 2;
        stick[0x12] = 26;
        stick[0x15..0x17].copy_from_slice(&3200u16.to_le_bytes());
        stick[0x17] = 3;
        stick[0x1A] = 4;
        stick[0x20..0x22].copy_from_slice(&2400u16.to_le_bytes());
        table.extend(&stick);
        table.extend(b"Controller0-ChannelA-DIMM1\0BANK 0\0Kingston\0KF3200C16D4/16GX\0\0");
        let mut empty_slot = vec![0u8; 0x28];
        empty_slot[0] = 17;
        empty_slot[1] = 0x28;
        table.extend(&empty_slot);
        table.extend([0, 0]);
        let mut cpu = vec![0u8; 0x30];
        cpu[0] = 4;
        cpu[1] = 0x30;
        cpu[0x14..0x16].copy_from_slice(&4900u16.to_le_bytes());
        cpu[0x23] = 12;
        table.extend(&cpu);
        table.extend([0, 0]);
        table.extend([127, 4, 0, 0, 0, 0]);
        let mut raw = vec![0, 3, 4, 0];
        raw.extend((table.len() as u32).to_le_bytes());
        raw.extend(table);
        raw
    }

    #[test]
    fn the_firmware_table_names_the_memory_the_board_and_the_cores() {
        let report = smbios(&smbios_table());
        let mem = report["mem"].as_array().unwrap();
        assert_eq!(mem.len(), 1, "an empty slot is not a stick");
        assert_eq!(mem[0]["maker"], "Kingston");
        assert_eq!(mem[0]["part"], "KF3200C16D4/16GX");
        assert_eq!(mem[0]["speed"], 3200);
        assert_eq!(mem[0]["clock"], 2400);
        assert_eq!(mem[0]["kind"], 26);
        assert_eq!(mem[0]["slot"], "Controller0-ChannelA-DIMM1");
        assert_eq!(report["board"], "ASUSTeK COMPUTER INC. PRIME Z690-P D4");
        assert_eq!(report["physical"], 12);
        assert_eq!(report["mhz"], 4900);
        let hardware = parse_hardware(&serde_json::json!({ "mem": report["mem"] }));
        let memory = hardware.memory.unwrap();
        assert_eq!(memory.kind.as_deref(), Some("DDR4"));
        assert_eq!(memory.configured_mhz, Some(2400));
        assert_eq!(smbios(&[]), serde_json::Value::Null);
        assert_eq!(
            smbios(&[0, 3, 4, 0, 200, 0, 0, 0, 17, 2])["mem"],
            serde_json::json!([])
        );
    }

    #[test]
    fn cores_and_threads_come_from_the_processor_list() {
        let mut raw = Vec::new();
        for (efficient, mask) in [(false, 0b11u64), (false, 0b1100), (true, 0b1_0000)] {
            let mut entry = vec![0u8; 48];
            entry[4..8].copy_from_slice(&48u32.to_le_bytes());
            entry[9] = u8::from(!efficient);
            entry[30..32].copy_from_slice(&1u16.to_le_bytes());
            entry[32..40].copy_from_slice(&mask.to_le_bytes());
            raw.extend(entry);
        }
        assert_eq!(core_counts(&raw), (Some(3), Some(5)));
        assert_eq!(core_counts(&[]), (None, None));
        assert_eq!(core_counts(&raw[..20]), (None, None));
    }

    #[test]
    fn a_drive_is_named_and_sorted_from_its_descriptor() {
        let mut raw = vec![0u8; 40];
        raw[16..20].copy_from_slice(&40u32.to_le_bytes());
        raw[28..32].copy_from_slice(&17u32.to_le_bytes());
        raw.extend(b"Samsung SSD 980 PRO 1TB         \0");
        let disk = disk_from_descriptor(&raw, Some(false)).unwrap();
        assert_eq!(disk["name"], "Samsung SSD 980 PRO 1TB");
        assert_eq!(disk["bus"], "NVMe");
        assert_eq!(disk["media"], "SSD");
        let mut sata = vec![0u8; 40];
        sata[12..16].copy_from_slice(&40u32.to_le_bytes());
        sata[16..20].copy_from_slice(&45u32.to_le_bytes());
        sata[28..32].copy_from_slice(&11u32.to_le_bytes());
        sata.extend(b"WDC\0\0WD10EZEX-08WN4A0\0");
        let disk = disk_from_descriptor(&sata, Some(true)).unwrap();
        assert_eq!(disk["name"], "WDC WD10EZEX-08WN4A0");
        assert_eq!(disk["media"], "HDD");
        let hardware = parse_hardware(
            &serde_json::json!({ "disks": [disk_from_descriptor(&raw, Some(false)).unwrap(), disk] }),
        );
        let kinds: Vec<&str> = hardware.disks.iter().map(|d| d.kind.as_str()).collect();
        assert_eq!(kinds, ["NVMe SSD", "HDD"]);
        assert!(disk_from_descriptor(&[0u8; 40], None).is_none());
    }

    #[test]
    fn the_script_only_fills_what_the_native_reading_missed() {
        let native = serde_json::json!({ "cpu": "Intel(R) Core(TM) i7-12700KF", "ram": 34_359_738_368.0, "mem": [], "board": "" });
        let gaps = report_gaps(&native);
        assert!(!gaps.contains(&"cpu") && gaps.contains(&"mem") && gaps.contains(&"board"));
        let script = serde_json::json!({ "cpu": "Other", "mem": [{ "kind": 26 }], "board": "MSI B660", "screen": null });
        let merged = fill_gaps(native.clone(), Some(script));
        assert_eq!(merged["cpu"], "Intel(R) Core(TM) i7-12700KF");
        assert_eq!(merged["mem"][0]["kind"], 26);
        assert_eq!(merged["board"], "MSI B660");
        assert_eq!(fill_gaps(native.clone(), None), native);
        assert_eq!(
            registry_number(&8_589_934_592u64.to_le_bytes()),
            Some(8_589_934_592)
        );
        assert_eq!(registry_number(&4096u32.to_le_bytes()), Some(4096));
        assert_eq!(registry_number(&[1, 2]), None);
        assert_eq!(registry_number(&[0; 8]), None);
    }

    #[cfg(windows)]
    #[test]
    fn this_pc_is_read_without_the_script() {
        let report = crate::platform::hardware_report(&[]);
        println!("{report:#}");
        for key in ["cpu", "cpu_cores", "ram", "build", "version"] {
            assert!(!empty(&report[key]), "{key} missing: {report}");
        }
        let info = parse_value(&report).unwrap();
        assert!(info.cpu_cores.unwrap() >= 1 && info.ram_gb.unwrap() >= 1.0);
        assert!(windows_build(info.os_version.as_deref().unwrap()).is_some());
    }

    #[test]
    fn reads_memory_disks_and_screen() {
        let v: serde_json::Value = serde_json::from_str(
            r#"{"mem":[{"maker":"Kingston","part":"KF560C40-16 ","speed":6000,"clock":5600,"kind":34,"slot":"Controller0-ChannelA-DIMM1"},{"maker":"Kingston","part":"KF560C40-16","speed":6000,"clock":5600,"kind":34,"slot":"Controller0-ChannelB-DIMM1"}],"physical":12,"mhz":3600,"disks":[{"name":"Samsung SSD 990","media":"SSD","bus":"NVMe","size":2000398934016},{"name":"WD Blue","media":"HDD","bus":"SATA","size":1000204886016}],"screen":{"w":2560,"h":1440,"hz":165},"board":"ASUSTeK COMPUTER INC. PRIME Z690-P"}"#,
        )
        .unwrap();
        let h = parse_hardware(&v);
        let m = h.memory.unwrap();
        assert_eq!(m.kind.as_deref(), Some("DDR5"));
        assert_eq!(
            (m.speed_mhz, m.configured_mhz, m.sticks, m.channels),
            (Some(6000), Some(5600), 2, Some(2))
        );
        assert_eq!((m.rated_mhz, m.mixed), (None, false));
        assert_eq!(m.makers, vec!["Kingston".to_string()]);
        assert_eq!(m.parts, vec!["KF560C40-16".to_string()]);
        assert_eq!((h.cpu_physical, h.cpu_mhz), (Some(12), Some(3600)));
        assert_eq!(h.disks[0].kind, "NVMe SSD");
        assert_eq!(h.disks[1].kind, "HDD");
        assert_eq!(h.disks[0].size_gb, Some(2000.0));
        assert_eq!(
            h.screen,
            Some(Screen {
                width: 2560,
                height: 1440,
                hz: Some(165)
            })
        );
        assert_eq!(
            h.board.as_deref(),
            Some("ASUSTeK COMPUTER INC. PRIME Z690-P")
        );
    }

    #[test]
    fn names_memory_makers_from_jedec_codes() {
        assert_eq!(memory_maker("CE00000000000000").as_deref(), Some("Samsung"));
        assert_eq!(memory_maker("859B").as_deref(), Some("Crucial"));
        assert_eq!(memory_maker("0000"), None);
        assert_eq!(
            memory_maker("G Skill Intl").as_deref(),
            Some("G Skill Intl")
        );
        assert_eq!(channels_of(&["DIMM_A1".into()], 1), Some(1));
        assert_eq!(
            channels_of(&["DIMM_A1".into(), "DIMM_B1".into()], 2),
            Some(2)
        );
        let msi: Vec<String> = [
            "Controller0-DIMMA1",
            "Controller0-DIMMA2",
            "Controller1-DIMMB1",
            "Controller1-DIMMB2",
        ]
        .map(String::from)
        .to_vec();
        assert_eq!(channels_of(&msi, 4), Some(2));
        assert_eq!(
            channels_of(
                &["Controller0-DIMMA1".into(), "Controller0-DIMMA2".into()],
                2
            ),
            Some(1)
        );
        assert_eq!(rated_speed("TEAMGROUP-UD4-3600"), Some(3600));
        assert_eq!(rated_speed("KF560C40-16"), None);
        assert_eq!(rated_speed("CMK32GX4M2E3200C16"), Some(3200));
        assert_eq!(rated_speed("F4-3600C16-8GVKC"), Some(3600));
    }

    #[test]
    fn reads_the_windows_build_from_its_version() {
        assert_eq!(windows_build("10.0.26100"), Some(26100));
        assert_eq!(windows_build("10.0.22631.4460"), Some(22631));
        assert_eq!(windows_build("10.0"), None);
        assert_eq!(windows_build("10.0.x"), None);
    }

    #[test]
    fn graphics_features_never_panic_and_are_unknown_off_windows() {
        let features = crate::platform::graphics_features();
        if !cfg!(windows) {
            assert_eq!(features, crate::platform::GraphicsFeatures::default());
        }
    }

    #[test]
    fn a_peak_commit_needs_its_margin_under_the_commit_limit() {
        assert!(!commit_short(54.0, 40.0));
        assert!(!commit_short(40.0 + COMMIT_MARGIN_GB, 40.0));
        assert!(commit_short(40.0 + COMMIT_MARGIN_GB - 0.1, 40.0));
        assert!(commit_short(34.0, 40.0));
    }

    #[test]
    fn commit_pages_become_gigabytes_to_one_decimal() {
        use crate::platform::commit_from_pages;
        let charge = commit_from_pages(14_155_776, 2_621_440, 4096).unwrap();
        assert_eq!(charge.limit_gb, 54.0);
        assert_eq!(charge.used_gb, 10.0);
        assert_eq!(
            commit_from_pages(0, 10, 4096),
            None,
            "an empty limit is no answer"
        );
        assert_eq!(commit_from_pages(10, 10, 0), None, "a page size is needed");
    }
}
