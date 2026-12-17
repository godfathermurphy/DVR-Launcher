use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub(crate) const SITE: &str = "https://reshade.me";
const PACKAGE_LIST: &str =
    "https://raw.githubusercontent.com/crosire/reshade-shaders/list/EffectPackages.ini";

const MAX_PAGE: u64 = 4 << 20;
const MAX_LIST: u64 = 1 << 20;
const MAX_SETUP: u64 = 64 << 20;
const MAX_DLL: u64 = 64 << 20;
const MAX_PACKAGE: u64 = 256 << 20;
const MAX_PACKAGE_FILES: u64 = 1 << 30;
const MAX_ENTRIES: usize = 20_000;

const DLL: &str = "dxgi.dll";
const DLL_OFF: &str = "dxgi.dll.off";
const INI: &str = "ReShade.ini";
const SHADERS: &str = "reshade-shaders";
const PRESETS: &str = "reshade-presets";
const RECORD: &str = "record.json";
const FILES: &str = "files";
const DOWNLOADS: &str = "download";

pub(crate) const SWEETFX: &str = "SweetFX by CeeJay.dk";

const NEVER_COPIED: &[&str] = &[
    "exe", "dll", "addon", "addon32", "addon64", "bat", "cmd", "ps1", "vbs", "js", "msi", "com",
    "scr",
];

pub(crate) fn setup_link(page: &str) -> Option<(String, String)> {
    const MARK: &str = "/downloads/ReShade_Setup_";
    let mut best: Option<([u32; 3], String)> = None;
    let mut rest = page;
    while let Some(at) = rest.find(MARK) {
        rest = &rest[at + MARK.len()..];
        let Some(end) = rest.find(".exe") else {
            break;
        };
        let version = &rest[..end];
        let Some(key) = parse_version(version) else {
            continue;
        };
        if best.as_ref().is_none_or(|(seen, _)| key > *seen) {
            best = Some((key, version.to_owned()));
        }
    }
    best.map(|(_, version)| {
        let url = format!("{SITE}/downloads/ReShade_Setup_{version}.exe");
        (version, url)
    })
}

fn parse_version(text: &str) -> Option<[u32; 3]> {
    let parts: Vec<&str> = text.split('.').collect();
    let [a, b, c] = parts.as_slice() else {
        return None;
    };
    let number = |part: &str| {
        (!part.is_empty() && part.len() <= 6 && part.bytes().all(|b| b.is_ascii_digit()))
            .then(|| part.parse().ok())
            .flatten()
    };
    Some([number(a)?, number(b)?, number(c)?])
}

pub(crate) fn is_newer(latest: &str, installed: &str) -> bool {
    match (parse_version(latest), parse_version(installed)) {
        (Some(latest), Some(installed)) => latest > installed,
        _ => false,
    }
}

pub(crate) fn appended_zip(bytes: &[u8]) -> Option<&[u8]> {
    const END: &[u8; 4] = b"PK\x05\x06";
    if bytes.len() < 22 {
        return None;
    }
    let lowest = bytes.len().saturating_sub(22 + 0xFFFF);
    let end = (lowest..=bytes.len() - 22)
        .rev()
        .find(|&at| &bytes[at..at + 4] == END)?;
    let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
    let (size, offset) = (word(end + 12), word(end + 16));
    let start = end.checked_sub(size)?.checked_sub(offset)?;
    (start < end).then(|| &bytes[start..])
}

pub(crate) fn is_pe64_dll(bytes: &[u8]) -> bool {
    let half = |at: usize| {
        bytes
            .get(at..at + 2)
            .map(|s| u16::from_le_bytes([s[0], s[1]]))
    };
    let word = |at: usize| {
        bytes
            .get(at..at + 4)
            .map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]) as usize)
    };
    if bytes.get(..2) != Some(b"MZ") {
        return false;
    }
    let Some(pe) = word(0x3c) else {
        return false;
    };
    if pe.checked_add(26).is_none() || bytes.get(pe..pe + 4) != Some(b"PE\0\0") {
        return false;
    }
    let flags = half(pe + 22).unwrap_or(0);
    half(pe + 4) == Some(0x8664)
        && flags & 0x2000 != 0
        && flags & 0x0002 != 0
        && half(pe + 24) == Some(0x20b)
}

fn names_reshade(bytes: &[u8]) -> bool {
    let wide: Vec<u8> = "ReShade"
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect();
    bytes.windows(wide.len()).any(|window| window == wide)
}

fn names_other_injector(bytes: &[u8]) -> bool {
    ["OptiScaler", "Special K", "SpecialK"].iter().any(|name| {
        let wide: Vec<u8> = name.encode_utf16().flat_map(u16::to_le_bytes).collect();
        bytes.windows(wide.len()).any(|window| window == wide)
            || bytes
                .windows(name.len())
                .any(|window| window == name.as_bytes())
    })
}

fn is_their_reshade(bytes: &[u8]) -> bool {
    is_pe64_dll(bytes) && names_reshade(bytes) && !names_other_injector(bytes)
}

pub(crate) fn file_version(bytes: &[u8]) -> Option<String> {
    let key: Vec<u8> = "VS_VERSION_INFO"
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect();
    let signature = 0xFEEF_04BDu32.to_le_bytes();
    let mut from = 0;
    while let Some(at) = bytes[from..].windows(key.len()).position(|w| w == key) {
        let start = from + at + key.len();
        let end = (start + 64).min(bytes.len());
        if let Some(found) = bytes[start..end].windows(4).position(|w| w == signature) {
            let base = start + found;
            let word = |at: usize| {
                bytes
                    .get(base + at..base + at + 4)
                    .map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
            };
            if let (Some(0x0001_0000), Some(high), Some(low)) = (word(4), word(8), word(12)) {
                return Some(format!("{}.{}.{}", high >> 16, high & 0xFFFF, low >> 16));
            }
        }
        from = start;
    }
    None
}

type Seen = BTreeMap<PathBuf, (Option<std::time::SystemTime>, u64, Option<String>)>;
static SEEN: Mutex<Seen> = Mutex::new(BTreeMap::new());

fn reshade_from_elsewhere(dll: &Path) -> Option<String> {
    let meta = fs::metadata(dll).ok().filter(|m| m.is_file())?;
    if meta.len() > MAX_DLL {
        return None;
    }
    let key = (meta.modified().ok(), meta.len());
    let mut seen = SEEN.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some((time, len, found)) = seen.get(dll) {
        if (*time, *len) == key {
            return found.clone();
        }
    }
    let found = fs::read(dll)
        .ok()
        .filter(|bytes| is_their_reshade(bytes))
        .map(|bytes| file_version(&bytes).unwrap_or_default());
    seen.insert(dll.to_path_buf(), (key.0, key.1, found.clone()));
    found
}

fn not_reshade() -> String {
    msg_str!("The download from reshade.me is not ReShade: nothing was kept.").to_owned()
}

pub(crate) fn dll_from_setup(setup: &[u8]) -> Result<Vec<u8>, String> {
    let zip = appended_zip(setup).ok_or_else(not_reshade)?;
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(zip)).map_err(|_| not_reshade())?;
    let mut entry = archive
        .by_name("ReShade64.dll")
        .map_err(|_| not_reshade())?;
    if entry.size() > MAX_DLL {
        return Err(not_reshade());
    }
    let mut dll = Vec::new();
    Read::take(&mut entry, MAX_DLL + 1)
        .read_to_end(&mut dll)
        .map_err(|_| not_reshade())?;
    if dll.len() as u64 > MAX_DLL || !is_pe64_dll(&dll) || !names_reshade(&dll) {
        return Err(not_reshade());
    }
    Ok(dll)
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Package {
    pub name: String,
    pub description: String,
    install: Vec<String>,
    texture_install: Option<Vec<String>>,
    download: String,
    pub repository: Option<String>,
    pub required: bool,
    pub recommended: bool,
    deny: Vec<String>,
}

fn inside_shaders(path: &str) -> Option<Vec<String>> {
    let path = path.trim();
    let path = path
        .strip_prefix(".\\")
        .or_else(|| path.strip_prefix("./"))
        .unwrap_or(path);
    let parts = crate::build_zip::entry_parts(path)?;
    match parts.first() {
        Some(first) if first.eq_ignore_ascii_case(SHADERS) => {
            Some(parts.into_iter().map(str::to_owned).collect())
        }
        _ => None,
    }
}

fn on_github(url: &str) -> bool {
    url.starts_with("https://github.com/")
}

pub(crate) fn parse_packages(text: &str) -> Vec<Package> {
    #[derive(Default)]
    struct Raw {
        name: String,
        description: String,
        install: String,
        texture: Option<String>,
        download: String,
        repository: Option<String>,
        required: bool,
        enabled: bool,
        deny: Vec<String>,
    }
    let mut raws: Vec<Raw> = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            raws.push(Raw::default());
            continue;
        }
        let (Some(raw), Some((key, value))) = (raws.last_mut(), line.split_once('=')) else {
            continue;
        };
        let value = value.trim().to_owned();
        match key.trim() {
            "PackageName" => raw.name = value,
            "PackageDescription" => raw.description = value,
            "InstallPath" => raw.install = value,
            "TextureInstallPath" => raw.texture = Some(value),
            "DownloadUrl" => raw.download = value,
            "RepositoryUrl" => raw.repository = Some(value),
            "Required" => raw.required = value == "1",
            "Enabled" => raw.enabled = value == "1",
            "DenyEffectFiles" => {
                raw.deny = value
                    .split(',')
                    .map(|name| name.trim().to_owned())
                    .filter(|name| !name.is_empty())
                    .collect()
            }
            _ => {}
        }
    }
    raws.into_iter()
        .filter_map(|raw| {
            if raw.name.is_empty() || !on_github(&raw.download) {
                return None;
            }
            let install = inside_shaders(&raw.install)?;
            let texture_install = match &raw.texture {
                Some(path) => Some(inside_shaders(path)?),
                None => None,
            };
            Some(Package {
                name: raw.name,
                description: raw.description,
                install,
                texture_install,
                download: raw.download,
                repository: raw.repository.filter(|url| on_github(url)),
                required: raw.required,
                recommended: raw.required || raw.enabled,
                deny: raw.deny,
            })
        })
        .collect()
}

pub(crate) fn ini_get(text: &str, section: &str, key: &str) -> Option<String> {
    let mut current = "";
    for line in text.lines() {
        let line = line.trim();
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            current = name.trim();
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            if current.eq_ignore_ascii_case(section) && k.trim().eq_ignore_ascii_case(key) {
                return Some(v.trim().to_owned());
            }
        }
    }
    None
}

pub(crate) fn ini_set(text: &str, section: &str, key: &str, value: &str) -> String {
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    let header = format!("[{section}]");
    let line = format!("{key}={value}");
    let start = lines
        .iter()
        .position(|l| l.trim().eq_ignore_ascii_case(&header));
    match start {
        None => {
            while lines.last().is_some_and(|l| l.trim().is_empty()) {
                lines.pop();
            }
            if !lines.is_empty() {
                lines.push(String::new());
            }
            lines.push(header);
            lines.push(line);
        }
        Some(start) => {
            let end = (start + 1..lines.len())
                .find(|&i| lines[i].trim_start().starts_with('['))
                .unwrap_or(lines.len());
            let found = (start + 1..end).find(|&i| {
                lines[i]
                    .split_once('=')
                    .is_some_and(|(k, _)| k.trim().eq_ignore_ascii_case(key))
            });
            match found {
                Some(at) => lines[at] = line,
                None => {
                    let mut last = end;
                    while last > start + 1 && lines[last - 1].trim().is_empty() {
                        last -= 1;
                    }
                    lines.insert(last, line);
                }
            }
        }
    }
    let mut out = lines.join("\r\n");
    out.push_str("\r\n");
    out
}

pub(crate) fn configured(text: &str) -> String {
    const DEFAULTS: &[(&str, &str, &str)] = &[
        (
            "GENERAL",
            "EffectSearchPaths",
            ".\\reshade-shaders\\Shaders\\**",
        ),
        (
            "GENERAL",
            "TextureSearchPaths",
            ".\\reshade-shaders\\Textures\\**",
        ),
        ("GENERAL", "PresetPath", ".\\ReShadePreset.ini"),
        ("GENERAL", "PerformanceMode", "1"),
        ("GENERAL", "SkipLoadingDisabledEffects", "1"),
        ("INPUT", "KeyOverlay", "36,0,0,0"),
        ("INPUT", "KeyEffects", "145,0,0,0"),
        ("INPUT", "KeyScreenshot", "44,0,0,0"),
        ("INPUT", "GamepadNavigation", "0"),
        ("OVERLAY", "TutorialProgress", "4"),
        ("OVERLAY", "ShowFPS", "0"),
        ("SCREENSHOT", "FileFormat", "1"),
    ];
    let mut text = text.to_owned();
    for (section, key, value) in DEFAULTS {
        if ini_get(&text, section, key).is_none() {
            text = ini_set(&text, section, key, value);
        }
    }
    text
}

pub(crate) const LOOKS: &[&str] = &["none", "sharp", "vivid", "cinematic", "custom", "own"];

pub(crate) fn look_needs_sweetfx(id: &str) -> bool {
    matches!(id, "sharp" | "vivid" | "cinematic" | "custom")
}

pub(crate) struct Adjust {
    pub id: &'static str,
    file: &'static str,
    technique: &'static str,
    key: &'static str,
    pub min: f64,
    pub max: f64,
    pub step: f64,
    sign: f64,
}

const fn adjust(
    id: &'static str,
    file: &'static str,
    technique: &'static str,
    key: &'static str,
    range: (f64, f64),
    sign: f64,
) -> Adjust {
    Adjust {
        id,
        file,
        technique,
        key,
        min: range.0,
        max: range.1,
        step: 0.05,
        sign,
    }
}

pub(crate) const ADJUSTS: &[Adjust] = &[
    adjust(
        "sharpness",
        "CAS.fx",
        "ContrastAdaptiveSharpen@CAS.fx",
        "Sharpening",
        (0.0, 1.0),
        1.0,
    ),
    adjust(
        "vibrance",
        "Vibrance.fx",
        "Vibrance@Vibrance.fx",
        "Vibrance",
        (0.0, 1.0),
        1.0,
    ),
    adjust(
        "contrast",
        "Curves.fx",
        "Curves@Curves.fx",
        "Contrast",
        (0.0, 0.6),
        1.0,
    ),
    adjust(
        "brightness",
        "Tonemap.fx",
        "Tonemap@Tonemap.fx",
        "Exposure",
        (-0.5, 0.5),
        1.0,
    ),
    adjust(
        "saturation",
        "Tonemap.fx",
        "Tonemap@Tonemap.fx",
        "Saturation",
        (-0.5, 0.5),
        1.0,
    ),
    adjust(
        "vignette",
        "Vignette.fx",
        "Vignette@Vignette.fx",
        "Amount",
        (0.0, 1.0),
        -1.0,
    ),
    adjust(
        "grain",
        "FilmGrain.fx",
        "FilmGrain@FilmGrain.fx",
        "Intensity",
        (0.0, 0.5),
        1.0,
    ),
];

fn snapped(adjust: &Adjust, value: f64) -> f64 {
    let value = value.clamp(adjust.min, adjust.max);
    ((value / adjust.step).round() * adjust.step * 100.0).round() / 100.0
}

pub(crate) fn tune_values(preset: &str) -> Vec<(&'static str, f64)> {
    let techniques = ini_get(preset, "", "Techniques").unwrap_or_default();
    let on = |technique: &str| {
        techniques
            .split(',')
            .any(|t| t.trim().eq_ignore_ascii_case(technique))
    };
    ADJUSTS
        .iter()
        .map(|a| {
            let value = if on(a.technique) {
                ini_get(preset, a.file, a.key)
                    .and_then(|v| v.parse::<f64>().ok())
                    .filter(|v| v.is_finite())
                    .map_or(0.0, |v| snapped(a, v * a.sign))
            } else {
                0.0
            };
            (a.id, value)
        })
        .collect()
}

pub(crate) fn custom_text(values: &[(&str, f64)]) -> String {
    let v = |id: &str| {
        values
            .iter()
            .find(|(k, _)| *k == id)
            .map_or(0.0, |(_, x)| *x)
    };
    let mut techniques: Vec<&str> = Vec::new();
    let mut sections = String::new();
    let (exposure, saturation) = (v("brightness"), v("saturation"));
    if exposure != 0.0 || saturation != 0.0 {
        techniques.push("Tonemap@Tonemap.fx");
        sections.push_str(&format!(
            "[Tonemap.fx]\r\nBleach=0.000000\r\nDefog=0.000000\r\nExposure={exposure:.6}\r\nFogColor=0.000000,0.000000,1.000000\r\nGamma=1.000000\r\nSaturation={saturation:.6}\r\n\r\n"
        ));
    }
    if v("vibrance") != 0.0 {
        techniques.push("Vibrance@Vibrance.fx");
        sections.push_str(&format!(
            "[Vibrance.fx]\r\nVibrance={:.6}\r\nVibranceRGBBalance=1.000000,1.000000,1.000000\r\nVibrance_Luma=0\r\n\r\n",
            v("vibrance")
        ));
    }
    if v("contrast") != 0.0 {
        techniques.push("Curves@Curves.fx");
        sections.push_str(&format!(
            "[Curves.fx]\r\nContrast={:.6}\r\nFormula=4\r\nMode=0\r\n\r\n",
            v("contrast")
        ));
    }
    if v("sharpness") != 0.0 {
        techniques.push("ContrastAdaptiveSharpen@CAS.fx");
        sections.push_str(&format!(
            "[CAS.fx]\r\nContrast=0.000000\r\nSharpening={:.6}\r\n\r\n",
            v("sharpness")
        ));
    }
    if v("vignette") != 0.0 {
        techniques.push("Vignette@Vignette.fx");
        sections.push_str(&format!(
            "[Vignette.fx]\r\nAmount={:.6}\r\nCenter=0.500000,0.500000\r\nRadius=1.600000\r\nRatio=1.000000\r\nSlope=2\r\nType=0\r\n\r\n",
            -v("vignette")
        ));
    }
    if v("grain") != 0.0 {
        techniques.push("FilmGrain@FilmGrain.fx");
        sections.push_str(&format!(
            "[FilmGrain.fx]\r\nIntensity={:.6}\r\nMean=0.500000\r\nSignalToNoiseRatio=6\r\nVariance=0.400000\r\n\r\n",
            v("grain")
        ));
    }
    let list = techniques.join(",");
    format!("Techniques={list}\r\nTechniqueSorting={list}\r\n\r\n{sections}")
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Tune {
    pub id: &'static str,
    pub value: f64,
    pub min: f64,
    pub max: f64,
    pub step: f64,
}

fn tune_view(values: Vec<(&'static str, f64)>) -> Vec<Tune> {
    values
        .into_iter()
        .filter_map(|(id, value)| {
            let a = ADJUSTS.iter().find(|a| a.id == id)?;
            Some(Tune {
                id,
                value,
                min: a.min,
                max: a.max,
                step: a.step,
            })
        })
        .collect()
}

pub(crate) fn has_standard(dir: &Path) -> bool {
    under(dir, &format!("{SHADERS}/Shaders/ReShade.fxh")).is_file()
}

pub(crate) fn failed_effects(dir: &Path) -> Vec<String> {
    let log = dir.join("ReShade.log");
    let modified = |path: &Path| fs::metadata(path).and_then(|m| m.modified()).ok();
    let standard = under(dir, &format!("{SHADERS}/Shaders/ReShade.fxh"));
    if let (Some(log), Some(repaired)) = (modified(&log), modified(&standard)) {
        if repaired >= log {
            return Vec::new();
        }
    }
    let Ok(bytes) = fs::read(&log) else {
        return Vec::new();
    };
    let text = String::from_utf8_lossy(&bytes[..bytes.len().min(8 << 20)]);
    let mut found: Vec<String> = Vec::new();
    for line in text.lines() {
        let Some((_, rest)) = line.split_once("Failed to compile '") else {
            continue;
        };
        let path = rest.split('\'').next().unwrap_or_default();
        let name = path.rsplit(['\\', '/']).next().unwrap_or(path).trim();
        if !name.is_empty() && !found.iter().any(|f| f == name) {
            found.push(name.to_owned());
        }
    }
    found
}

fn look_file(id: &str) -> String {
    format!("{PRESETS}/DVR Launcher-{id}.ini")
}

fn look_setting(id: &str) -> String {
    if id == "own" {
        return ".\\ReShadePreset.ini".to_owned();
    }
    format!(".\\{}", look_file(id).replace('/', "\\"))
}

pub(crate) fn look_of(ini: &str) -> &'static str {
    let path = ini_get(ini, "GENERAL", "PresetPath").unwrap_or_default();
    LOOKS
        .iter()
        .find(|id| **id != "own" && path.eq_ignore_ascii_case(&look_setting(id)))
        .copied()
        .unwrap_or("own")
}

fn look_text(id: &str) -> &'static str {
    if id == "custom" {
        return "Techniques=\r\nTechniqueSorting=\r\n";
    }
    match id {
        "sharp" => concat!(
            "Techniques=ContrastAdaptiveSharpen@CAS.fx\r\n",
            "TechniqueSorting=ContrastAdaptiveSharpen@CAS.fx\r\n\r\n",
            "[CAS.fx]\r\nContrast=0.000000\r\nSharpening=0.600000\r\n",
        ),
        "vivid" => concat!(
            "Techniques=Vibrance@Vibrance.fx,Curves@Curves.fx,ContrastAdaptiveSharpen@CAS.fx\r\n",
            "TechniqueSorting=Vibrance@Vibrance.fx,Curves@Curves.fx,ContrastAdaptiveSharpen@CAS.fx\r\n\r\n",
            "[CAS.fx]\r\nContrast=0.000000\r\nSharpening=0.400000\r\n\r\n",
            "[Curves.fx]\r\nContrast=0.150000\r\nFormula=4\r\nMode=0\r\n\r\n",
            "[Vibrance.fx]\r\nVibrance=0.250000\r\nVibranceRGBBalance=1.000000,1.000000,1.000000\r\nVibrance_Luma=0\r\n",
        ),
        "cinematic" => concat!(
            "Techniques=Tonemap@Tonemap.fx,Curves@Curves.fx,Vignette@Vignette.fx,FilmGrain@FilmGrain.fx\r\n",
            "TechniqueSorting=Tonemap@Tonemap.fx,Curves@Curves.fx,Vignette@Vignette.fx,FilmGrain@FilmGrain.fx\r\n\r\n",
            "[Curves.fx]\r\nContrast=0.250000\r\nFormula=4\r\nMode=0\r\n\r\n",
            "[FilmGrain.fx]\r\nIntensity=0.150000\r\nMean=0.500000\r\nSignalToNoiseRatio=6\r\nVariance=0.400000\r\n\r\n",
            "[Tonemap.fx]\r\nBleach=0.100000\r\nDefog=0.000000\r\nExposure=0.000000\r\nFogColor=0.000000,0.000000,1.000000\r\nGamma=1.000000\r\nSaturation=-0.100000\r\n\r\n",
            "[Vignette.fx]\r\nAmount=-0.500000\r\nCenter=0.500000,0.500000\r\nRadius=1.600000\r\nRatio=1.000000\r\nSlope=2\r\nType=0\r\n",
        ),
        _ => "Techniques=\r\nTechniqueSorting=\r\n",
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Record {
    pub version: String,
    pub dll_sha256: String,
    pub dll_bytes: u64,
    pub on: bool,
    pub ini: bool,
    pub packages: BTreeMap<String, Vec<String>>,
    pub looks: Vec<String>,
    pub adopted: bool,
    pub preset: Option<String>,
}

fn read_record(store: &Path) -> Option<Record> {
    serde_json::from_slice(&fs::read(store.join(RECORD)).ok()?).ok()
}

fn write_record(store: &Path, record: &Record) -> Result<(), String> {
    fs::create_dir_all(store).map_err(failed)?;
    let bytes = serde_json::to_vec_pretty(record).map_err(|error| error.to_string())?;
    write_atomic(&store.join(RECORD), &bytes)
}

fn failed(error: impl std::fmt::Display) -> String {
    msg!("Could not change ReShade's files: {error}")
}

fn under(root: &Path, relative: &str) -> PathBuf {
    relative
        .split('/')
        .fold(root.to_path_buf(), |path, part| path.join(part))
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(failed)?;
    }
    let mut part = path.as_os_str().to_owned();
    part.push(".part");
    let part = PathBuf::from(part);
    fs::File::create(&part)
        .and_then(|mut file| file.write_all(bytes))
        .map_err(failed)?;
    if path.exists() {
        fs::remove_file(path).map_err(failed)?;
    }
    fs::rename(&part, path).map_err(failed)
}

fn place(dir: &Path, store: &Path, relative: &str, bytes: &[u8]) -> Result<(), String> {
    write_atomic(&under(dir, relative), bytes)?;
    write_atomic(&under(&store.join(FILES), relative), bytes)
}

fn sha256(bytes: &[u8]) -> String {
    ring::digest::digest(&ring::digest::SHA256, bytes)
        .as_ref()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn is_ours(path: &Path, record: &Record) -> bool {
    !record.dll_sha256.is_empty()
        && fs::read(path).is_ok_and(|bytes| sha256(&bytes) == record.dll_sha256)
}

fn looks_ours(path: &Path, record: &Record) -> bool {
    fs::metadata(path).is_ok_and(|m| m.is_file() && m.len() == record.dll_bytes)
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub(crate) struct State {
    pub performance: bool,
    pub repair: bool,
    pub failed_effects: Vec<String>,
    pub tune: Option<Vec<Tune>>,
    pub installed: bool,
    pub on: bool,
    pub version: Option<String>,
    pub foreign: bool,
    pub other: bool,
    pub adopted: bool,
    pub missing: bool,
    pub look: &'static str,
    pub packages: Vec<String>,
}

pub(crate) fn state(dir: &Path, store: &Path) -> State {
    let dll = dir.join(DLL);
    let Some(record) = read_record(store) else {
        let other = reshade_from_elsewhere(&dll);
        return State {
            foreign: dll.exists() && other.is_none(),
            other: other.is_some(),
            version: other.filter(|version| !version.is_empty()),
            look: "none",
            ..State::default()
        };
    };
    let on = looks_ours(&dll, &record);
    let off = looks_ours(&dir.join(DLL_OFF), &record);
    let ini = fs::read_to_string(dir.join(INI)).unwrap_or_default();
    let look = look_of(&ini);
    let tune = (look != "own").then(|| {
        let preset = if look == "none" {
            String::new()
        } else {
            fs::read_to_string(under(dir, &look_file(look))).unwrap_or_default()
        };
        tune_view(tune_values(&preset))
    });
    let failed = failed_effects(dir);
    State {
        performance: ini_get(&ini, "GENERAL", "PerformanceMode").as_deref() != Some("0"),
        repair: !has_standard(dir)
            && (look_needs_sweetfx(look) || !record.packages.is_empty() || !failed.is_empty()),
        failed_effects: failed,
        tune,
        installed: true,
        on,
        version: Some(record.version.clone()).filter(|version| !version.is_empty()),
        foreign: dll.exists() && !on,
        other: false,
        adopted: record.adopted,
        missing: !on && !off,
        look,
        packages: record.packages.keys().cloned().collect(),
    }
}

pub(crate) fn set_tune(dir: &Path, store: &Path, id: &str, value: f64) -> Result<(), String> {
    let mut record = read_record(store).ok_or_else(need_install)?;
    let adjust = ADJUSTS
        .iter()
        .find(|a| a.id == id)
        .ok_or_else(|| "unknown adjustment".to_owned())?;
    if !value.is_finite() {
        return Err("unknown value".into());
    }
    let ini = fs::read_to_string(dir.join(INI)).unwrap_or_default();
    let look = look_of(&ini);
    let preset = match look {
        "own" | "none" => String::new(),
        look => fs::read_to_string(under(dir, &look_file(look))).unwrap_or_default(),
    };
    let mut values = tune_values(&preset);
    for (name, now) in &mut values {
        if *name == adjust.id {
            *now = snapped(adjust, value);
        }
    }
    let file = look_file("custom");
    place(dir, store, &file, custom_text(&values).as_bytes())?;
    if !record.looks.contains(&file) {
        record.looks.push(file);
        write_record(store, &record)?;
    }
    set_look(dir, store, "custom")
}

pub(crate) fn custom_values(dir: &Path) -> Option<Vec<(&'static str, f64)>> {
    fs::read_to_string(under(dir, &look_file("custom")))
        .ok()
        .map(|preset| tune_values(&preset))
}

pub(crate) fn set_custom(dir: &Path, store: &Path, values: &[(&str, f64)]) -> Result<(), String> {
    let mut record = read_record(store).ok_or_else(need_install)?;
    let values: Vec<(&str, f64)> = ADJUSTS
        .iter()
        .map(|a| {
            let value = values
                .iter()
                .find(|(id, _)| *id == a.id)
                .map_or(
                    0.0,
                    |(_, v)| if v.is_finite() { snapped(a, *v) } else { 0.0 },
                );
            (a.id, value)
        })
        .collect();
    let file = look_file("custom");
    place(dir, store, &file, custom_text(&values).as_bytes())?;
    if !record.looks.contains(&file) {
        record.looks.push(file);
        write_record(store, &record)?;
    }
    set_look(dir, store, "custom")
}

pub(crate) fn set_performance(dir: &Path, store: &Path, on: bool) -> Result<(), String> {
    read_record(store).ok_or_else(need_install)?;
    let ini = fs::read_to_string(dir.join(INI)).unwrap_or_default();
    let ini = ini_set(
        &configured(&ini),
        "GENERAL",
        "PerformanceMode",
        if on { "1" } else { "0" },
    );
    place(dir, store, INI, ini.as_bytes())
}

pub(crate) fn adopt(dir: &Path, store: &Path) -> Result<(), String> {
    if read_record(store).is_some() {
        return Ok(());
    }
    let dll = fs::read(dir.join(DLL)).map_err(|_| {
        msg_str!("ReShade is no longer beside the program: nothing was changed.").to_owned()
    })?;
    if dll.len() as u64 > MAX_DLL || !is_their_reshade(&dll) {
        return Err(foreign());
    }
    let kept = keep_copy(dir, store, &dll);
    if kept.is_err() {
        let _ = fs::remove_dir_all(store);
    }
    kept
}

fn keep_copy(dir: &Path, store: &Path, dll: &[u8]) -> Result<(), String> {
    let sum = sha256(dll);
    let copy = store.join(FILES).join(DLL);
    write_atomic(&copy, dll)?;
    if fs::read(&copy).map(|bytes| sha256(&bytes)).ok().as_deref() != Some(sum.as_str()) {
        return Err(msg_str!(
            "The launcher's copy of ReShade did not match the one beside the program: nothing was changed."
        )
        .to_owned());
    }
    if let Ok(ini) = fs::read(dir.join(INI)) {
        write_atomic(&store.join(FILES).join(INI), &ini)?;
    }
    write_record(
        store,
        &Record {
            version: file_version(dll).unwrap_or_default(),
            dll_sha256: sum,
            dll_bytes: dll.len() as u64,
            on: true,
            adopted: true,
            ..Record::default()
        },
    )
}

pub(crate) fn install(dir: &Path, store: &Path, version: &str, dll: &[u8]) -> Result<(), String> {
    let mut record = read_record(store).unwrap_or_default();
    if record.adopted {
        return Err(foreign());
    }
    for name in [DLL, DLL_OFF] {
        let path = dir.join(name);
        if path.exists() && !is_ours(&path, &record) {
            return Err(foreign());
        }
    }
    let first = record.dll_sha256.is_empty();
    let on = first || record.on;
    let (target, other) = if on { (DLL, DLL_OFF) } else { (DLL_OFF, DLL) };
    if dir.join(other).exists() {
        fs::remove_file(dir.join(other)).map_err(failed)?;
    }
    write_atomic(&dir.join(target), dll)?;
    write_atomic(&store.join(FILES).join(DLL), dll)?;
    let ini_path = dir.join(INI);
    let before = fs::read_to_string(&ini_path).ok();
    if before.is_none() {
        record.ini = true;
    }
    let ini = configured(before.as_deref().unwrap_or(""));
    place(dir, store, INI, ini.as_bytes())?;
    record.version = version.to_owned();
    record.dll_sha256 = sha256(dll);
    record.dll_bytes = dll.len() as u64;
    record.on = on;
    write_record(store, &record)
}

fn foreign() -> String {
    msg_str!("This build's folder already has a dxgi.dll that is not the launcher's ReShade. It is left alone, so ReShade cannot go beside it.").to_owned()
}

fn need_install() -> String {
    msg_str!("Install ReShade first.").to_owned()
}

pub(crate) fn set_on(dir: &Path, store: &Path, on: bool) -> Result<(), String> {
    let mut record = read_record(store).ok_or_else(need_install)?;
    let (from, to) = if on { (DLL_OFF, DLL) } else { (DLL, DLL_OFF) };
    let (from, to) = (dir.join(from), dir.join(to));
    if to.exists() || (from.exists() && !is_ours(&from, &record)) {
        if !is_ours(&to, &record) {
            return Err(foreign());
        }
    } else if is_ours(&from, &record) {
        fs::rename(&from, &to).map_err(failed)?;
    } else {
        return Err(msg_str!(
            "ReShade's files are not in this build's folder. Press Play once to put them back, or install ReShade again."
        )
        .to_owned());
    }
    record.on = on;
    write_record(store, &record)
}

pub(crate) fn remove(dir: &Path, store: &Path) -> Result<(), String> {
    let Some(record) = read_record(store) else {
        return Ok(());
    };
    if record.adopted {
        let off = dir.join(DLL_OFF);
        if is_ours(&off, &record) && !dir.join(DLL).exists() {
            fs::rename(&off, dir.join(DLL)).map_err(failed)?;
        }
    } else {
        for name in [DLL, DLL_OFF] {
            let path = dir.join(name);
            if is_ours(&path, &record) {
                fs::remove_file(&path).map_err(failed)?;
            }
        }
    }
    let mut files: Vec<&String> = record.packages.values().flatten().collect();
    files.extend(&record.looks);
    for relative in files {
        let path = under(dir, relative);
        if path.is_file() {
            fs::remove_file(&path).map_err(failed)?;
        }
    }
    if record.ini {
        let _ = fs::remove_file(dir.join(INI));
    } else if let Ok(ini) = fs::read_to_string(dir.join(INI)) {
        if look_of(&ini) != "own" {
            let back = own_preset(&record);
            write_atomic(
                &dir.join(INI),
                ini_set(&ini, "GENERAL", "PresetPath", &back).as_bytes(),
            )?;
        }
    }
    for folder in [SHADERS, PRESETS] {
        remove_empty(&dir.join(folder));
    }
    fs::remove_dir_all(store).map_err(failed)
}

fn own_preset(record: &Record) -> String {
    record
        .preset
        .clone()
        .filter(|path| !path.trim().is_empty())
        .unwrap_or_else(|| look_setting("own"))
}

fn remove_empty(dir: &Path) {
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                remove_empty(&entry.path());
            }
        }
    }
    let _ = fs::remove_dir(dir);
}

pub(crate) fn set_look(dir: &Path, store: &Path, id: &str) -> Result<(), String> {
    let mut record = read_record(store).ok_or_else(need_install)?;
    if !LOOKS.contains(&id) {
        return Err("unknown look".into());
    }
    if id != "own" {
        let file = look_file(id);
        if !under(dir, &file).is_file() {
            place(dir, store, &file, look_text(id).as_bytes())?;
        }
        if !record.looks.contains(&file) {
            record.looks.push(file);
        }
    }
    let ini = fs::read_to_string(dir.join(INI)).unwrap_or_default();
    if record.preset.is_none() {
        let before = ini_get(&ini, "GENERAL", "PresetPath").filter(|_| look_of(&ini) == "own");
        record.preset = Some(before.unwrap_or_default());
    }
    let setting = if id == "own" {
        own_preset(&record)
    } else {
        look_setting(id)
    };
    let ini = ini_set(&configured(&ini), "GENERAL", "PresetPath", &setting);
    place(dir, store, INI, ini.as_bytes())?;
    write_record(store, &record)
}

struct Take {
    index: usize,
    to: Vec<String>,
}

fn source_folder(files: &[Vec<String>], kind: &str, extensions: &[&str]) -> Option<Vec<String>> {
    let named = files
        .iter()
        .flat_map(|parts| {
            (1..parts.len())
                .filter(|&n| parts[n - 1].eq_ignore_ascii_case(kind))
                .map(|n| parts[..n].to_vec())
        })
        .min_by_key(Vec::len);
    named.or_else(|| {
        files
            .iter()
            .filter(|parts| extensions.iter().any(|ext| has_extension(parts, ext)))
            .min_by_key(|parts| parts.len())
            .map(|parts| parts[..parts.len() - 1].to_vec())
    })
}

fn has_extension(parts: &[String], extension: &str) -> bool {
    parts.last().is_some_and(|name| {
        Path::new(name)
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case(extension))
    })
}

fn plan(package: &Package, files: &[(usize, Vec<String>)]) -> Result<Vec<Take>, String> {
    let paths: Vec<Vec<String>> = files.iter().map(|(_, parts)| parts.clone()).collect();
    let effects = source_folder(&paths, "Shaders", &["fx"]).ok_or_else(|| {
        msg!(
            "{name} has no effects in it: nothing was kept.",
            name = package.name
        )
    })?;
    let textures = package.texture_install.as_ref().and_then(|install| {
        source_folder(&paths, "Textures", &["png", "jpg", "jpeg", "dds"])
            .filter(|folder| !folder.starts_with(&effects))
            .map(|folder| (folder, install.clone()))
    });
    let mut takes = Vec::new();
    for (index, parts) in files {
        let name = parts.last().map(String::as_str).unwrap_or("");
        let extension = Path::new(name)
            .extension()
            .map(|ext| ext.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default();
        if NEVER_COPIED.contains(&extension.as_str()) {
            continue;
        }
        let place = if parts.starts_with(&effects) && parts.len() > effects.len() {
            if package
                .deny
                .iter()
                .any(|deny| deny.eq_ignore_ascii_case(name))
            {
                continue;
            }
            Some((&effects, &package.install))
        } else {
            textures
                .as_ref()
                .filter(|(folder, _)| parts.starts_with(folder) && parts.len() > folder.len())
                .map(|(folder, install)| (folder, install))
        };
        if let Some((folder, install)) = place {
            let mut to = install.clone();
            to.extend(parts[folder.len()..].iter().cloned());
            takes.push(Take { index: *index, to });
        }
    }
    Ok(takes)
}

pub(crate) fn install_package(
    dir: &Path,
    store: &Path,
    package: &Package,
    zip_path: &Path,
) -> Result<(), String> {
    let mut record = read_record(store).ok_or_else(need_install)?;
    let broken = |error: zip::result::ZipError| {
        msg!(
            "{name} could not be read: {error}. Nothing was kept.",
            name = package.name
        )
    };
    let file = fs::File::open(zip_path).map_err(failed)?;
    let mut archive = zip::ZipArchive::new(file).map_err(broken)?;
    if archive.len() > MAX_ENTRIES {
        return Err(too_large());
    }
    let mut files = Vec::new();
    let mut total = 0u64;
    for index in 0..archive.len() {
        let entry = archive.by_index(index).map_err(broken)?;
        if entry.is_dir() || entry.is_symlink() {
            continue;
        }
        let raw = entry.name().map_err(broken)?.into_owned();
        let Some(parts) = crate::build_zip::entry_parts(&raw) else {
            continue;
        };
        if parts.is_empty() {
            continue;
        }
        total = total.saturating_add(entry.size());
        files.push((index, parts.into_iter().map(str::to_owned).collect()));
    }
    if total > MAX_PACKAGE_FILES {
        return Err(too_large());
    }
    let takes = plan(package, &files)?;
    let known: std::collections::HashSet<String> = record
        .packages
        .values()
        .flatten()
        .chain(&record.looks)
        .map(|file| file.to_ascii_lowercase())
        .collect();
    let mut placed = Vec::new();
    let mut taken = 0u64;
    let mut outcome = Ok(());
    for take in takes {
        let relative = take.to.join("/");
        if under(dir, &relative).exists() && !known.contains(&relative.to_ascii_lowercase()) {
            continue;
        }
        let result = archive
            .by_index(take.index)
            .map_err(broken)
            .and_then(|mut entry| {
                let mut bytes = Vec::new();
                Read::take(&mut entry, MAX_PACKAGE_FILES + 1 - taken)
                    .read_to_end(&mut bytes)
                    .map_err(failed)?;
                taken += bytes.len() as u64;
                if taken > MAX_PACKAGE_FILES {
                    return Err(too_large());
                }
                place(dir, store, &relative, &bytes)?;
                placed.push(relative);
                Ok(())
            });
        if result.is_err() {
            outcome = result;
            break;
        }
    }
    placed.sort();
    placed.dedup();
    let entry = record.packages.entry(package.name.clone()).or_default();
    entry.extend(placed);
    entry.sort();
    entry.dedup();
    write_record(store, &record)?;
    outcome
}

fn too_large() -> String {
    msg_str!("The download is larger than it should be: nothing was kept.").to_owned()
}

pub(crate) fn remove_package(dir: &Path, store: &Path, name: &str) -> Result<(), String> {
    let mut record = read_record(store).ok_or_else(need_install)?;
    let Some(files) = record.packages.remove(name) else {
        return Ok(());
    };
    let kept: std::collections::HashSet<String> = record
        .packages
        .values()
        .flatten()
        .map(|f| f.to_ascii_lowercase())
        .collect();
    for relative in files {
        if kept.contains(&relative.to_ascii_lowercase()) {
            continue;
        }
        let _ = fs::remove_file(under(dir, &relative));
        let _ = fs::remove_file(under(&store.join(FILES), &relative));
    }
    remove_empty(&dir.join(SHADERS));
    if name == SWEETFX {
        let ini = fs::read_to_string(dir.join(INI)).unwrap_or_default();
        if look_needs_sweetfx(look_of(&ini)) {
            write_record(store, &record)?;
            return set_look(dir, store, "none");
        }
    }
    write_record(store, &record)
}

pub(crate) fn follow(dir: &Path, store: &Path) -> Option<String> {
    let record = read_record(store)?;
    let wanted = dir.join(if record.on { DLL } else { DLL_OFF });
    let other = dir.join(if record.on { DLL_OFF } else { DLL });
    if wanted.exists() || other.exists() {
        let mut keep: Vec<String> = record.looks.clone();
        keep.push(INI.to_owned());
        for relative in keep {
            if let Ok(bytes) = fs::read(under(dir, &relative)) {
                let _ = write_atomic(&under(&store.join(FILES), &relative), &bytes);
            }
        }
        return None;
    }
    if dir.join(DLL).exists() {
        return Some(
            "A dxgi.dll that is not the launcher's ReShade is beside the program: ReShade was not put back."
                .into(),
        );
    }
    let copy = store.join(FILES);
    match fs::read(copy.join(DLL)) {
        Ok(dll) if sha256(&dll) == record.dll_sha256 => {
            if let Err(error) = write_atomic(&wanted, &dll) {
                return Some(format!("Could not put ReShade back: {error}"));
            }
        }
        _ => {
            return Some(
                "ReShade's files are gone from the build's folder and the launcher's copy is missing: install it again on the Graphics tab."
                    .into(),
            )
        }
    }
    let mut files: Vec<&String> = record.packages.values().flatten().collect();
    files.extend(&record.looks);
    let ini = INI.to_owned();
    if copy.join(INI).is_file() {
        files.push(&ini);
    }
    let mut missing = 0;
    for relative in files {
        let to = under(dir, relative);
        if to.exists() {
            continue;
        }
        match fs::read(under(&copy, relative)) {
            Ok(bytes) => {
                if write_atomic(&to, &bytes).is_err() {
                    missing += 1;
                }
            }
            Err(_) => missing += 1,
        }
    }
    let gaps = if missing > 0 {
        format!(" {missing} of its files could not be put back.")
    } else {
        String::new()
    };
    Some(format!(
        "Put ReShade {} back beside the program from the launcher's copy (the build's folder was replaced).{gaps}",
        record.version
    ))
}

fn allowed(url: &str) -> bool {
    [
        "https://reshade.me/",
        "https://github.com/",
        "https://codeload.github.com/",
        "https://raw.githubusercontent.com/",
    ]
    .iter()
    .any(|host| url.starts_with(host))
}

fn get(url: &str, max: u64, progress: &dyn Fn(u64)) -> Result<Vec<u8>, String> {
    let unreachable = |error: &dyn std::fmt::Display| msg!("Could not download {url}: {error}");
    if !allowed(url) {
        return Err(unreachable(&"not an allowed address"));
    }
    let agent = crate::net::builder()
        .timeout_connect(Duration::from_secs(20))
        .timeout_read(Duration::from_secs(60))
        .user_agent(crate::brand::USER_AGENT)
        .build();
    let response = agent.get(url).call().map_err(|e| unreachable(&e))?;
    if !allowed(response.get_url()) {
        return Err(unreachable(&"sent on to another site"));
    }
    if response
        .header("Content-Length")
        .and_then(|length| length.parse::<u64>().ok())
        .is_some_and(|length| length > max)
    {
        return Err(too_large());
    }
    let mut reader = response.into_reader().take(max + 1);
    let mut bytes = Vec::new();
    let mut buffer = vec![0u8; 1 << 16];
    loop {
        let read = reader.read(&mut buffer).map_err(|e| unreachable(&e))?;
        if read == 0 {
            break;
        }
        bytes.extend_from_slice(&buffer[..read]);
        progress(bytes.len() as u64);
    }
    if bytes.len() as u64 > max {
        return Err(too_large());
    }
    Ok(bytes)
}

pub(crate) fn latest() -> Result<(String, String), String> {
    let page = get(&format!("{SITE}/"), MAX_PAGE, &|_| {})?;
    setup_link(&String::from_utf8_lossy(&page))
        .ok_or_else(|| msg_str!("reshade.me did not say which ReShade is the newest.").to_owned())
}

pub(crate) fn packages(cache: &Path) -> Result<Vec<Package>, String> {
    match get(PACKAGE_LIST, MAX_LIST, &|_| {}) {
        Ok(bytes) => {
            let _ = write_atomic(cache, &bytes);
            Ok(parse_packages(&String::from_utf8_lossy(&bytes)))
        }
        Err(error) => match fs::read(cache) {
            Ok(bytes) => Ok(parse_packages(&String::from_utf8_lossy(&bytes))),
            Err(_) => Err(error),
        },
    }
}

pub(crate) fn cached_packages(cache: &Path) -> Vec<Package> {
    fs::read(cache)
        .map(|bytes| parse_packages(&String::from_utf8_lossy(&bytes)))
        .unwrap_or_default()
}

pub(crate) fn download_and_install(
    dir: &Path,
    store: &Path,
    (version, url): &(String, String),
    progress: &dyn Fn(u64),
) -> Result<(), String> {
    let setup = get(url, MAX_SETUP, progress)?;
    let dll = dll_from_setup(&setup)?;
    install(dir, store, version, &dll)
}

pub(crate) fn download_package(
    dir: &Path,
    store: &Path,
    package: &Package,
    progress: &dyn Fn(u64),
) -> Result<(), String> {
    let bytes = get(&package.download, MAX_PACKAGE, progress)?;
    let downloads = store.join(DOWNLOADS);
    fs::create_dir_all(&downloads).map_err(failed)?;
    let file = downloads.join(format!("package-{}.zip", std::process::id()));
    fs::write(&file, &bytes).map_err(failed)?;
    let result = install_package(dir, store, package, &file);
    let _ = fs::remove_dir_all(&downloads);
    result
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Work {
    pub busy: Option<(String, String)>,
    pub said: Option<(String, String)>,
    pub latest: Option<(String, String)>,
    pub packages: Vec<Package>,
    pub checking: bool,
    pub checked: bool,
}

pub(crate) type Shared = Arc<Mutex<Work>>;

pub(crate) fn lock(work: &Shared) -> std::sync::MutexGuard<'_, Work> {
    work.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("vl-reshade-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn fake_dll() -> Vec<u8> {
        let mut dll = vec![0u8; 512];
        dll[..2].copy_from_slice(b"MZ");
        dll[0x3c..0x40].copy_from_slice(&0x80u32.to_le_bytes());
        dll[0x80..0x84].copy_from_slice(b"PE\0\0");
        dll[0x84..0x86].copy_from_slice(&0x8664u16.to_le_bytes());
        dll[0x96..0x98].copy_from_slice(&0x2022u16.to_le_bytes());
        dll[0x98..0x9a].copy_from_slice(&0x20bu16.to_le_bytes());
        let name: Vec<u8> = "ReShade"
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        dll[0x100..0x100 + name.len()].copy_from_slice(&name);
        dll
    }

    fn zip_of(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut out = std::io::Cursor::new(Vec::new());
        {
            let mut writer = zip::ZipWriter::new(&mut out);
            let options = zip::write::SimpleFileOptions::default();
            for (name, bytes) in files {
                writer.start_file(*name, options).unwrap();
                writer.write_all(bytes).unwrap();
            }
            writer.finish().unwrap();
        }
        out.into_inner()
    }

    fn fake_setup(dll: &[u8]) -> Vec<u8> {
        let mut setup = b"MZ fake setup program, never run".to_vec();
        setup.extend(std::iter::repeat_n(0x90u8, 4096));
        setup.extend(zip_of(&[
            ("ReShade32.dll", b"32-bit"),
            ("ReShade64.dll", dll),
        ]));
        setup
    }

    #[test]
    fn finds_the_zip_appended_to_a_setup_and_takes_reshade64_out() {
        let dll = fake_dll();
        let setup = fake_setup(&dll);
        let zip = appended_zip(&setup).expect("the appended zip");
        assert!(zip.starts_with(b"PK\x03\x04"), "cut at the ZIP's own start");
        assert_eq!(dll_from_setup(&setup).unwrap(), dll);
        let mut commented = fake_setup(&dll);
        let len = commented.len();
        commented[len - 2..].copy_from_slice(&5u16.to_le_bytes());
        commented.extend(b"hello");
        assert_eq!(dll_from_setup(&commented).unwrap(), dll);
        assert!(appended_zip(b"MZ just a program").is_none());
        let mut bad = setup.clone();
        let end = bad.len() - 22;
        bad[end + 16..end + 20].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(appended_zip(&bad).is_none());
    }

    #[test]
    fn only_a_64_bit_reshade_dll_is_taken() {
        let dll = fake_dll();
        assert!(is_pe64_dll(&dll));
        let mut x86 = dll.clone();
        x86[0x84..0x86].copy_from_slice(&0x14cu16.to_le_bytes());
        assert!(!is_pe64_dll(&x86));
        let mut exe = dll.clone();
        exe[0x96..0x98].copy_from_slice(&0x0022u16.to_le_bytes());
        assert!(!is_pe64_dll(&exe));
        let mut pe32 = dll.clone();
        pe32[0x98..0x9a].copy_from_slice(&0x10bu16.to_le_bytes());
        assert!(!is_pe64_dll(&pe32));
        assert!(!is_pe64_dll(b"MZ"));
        let mut far = dll.clone();
        far[0x3c..0x40].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(!is_pe64_dll(&far));
        let mut other = dll.clone();
        other[0x100..0x110].fill(0);
        assert!(dll_from_setup(&fake_setup(&other)).is_err());
        assert!(dll_from_setup(&fake_setup(&x86)).is_err());
    }

    #[test]
    fn reads_the_newest_setup_from_reshades_page() {
        let page = r#"<a href="/downloads/ReShade_Setup_6.7.3.exe">old</a>
            <a href="/downloads/ReShade_Setup_6.8.0.exe">Download ReShade 6.8.0</a>
            <a href="/downloads/ReShade_Setup_6.9.0_Addon.exe">with full add-on support</a>
            <a href="/downloads/ReShade_Setup_6.10.x.exe">broken</a>"#;
        assert_eq!(
            setup_link(page),
            Some((
                "6.8.0".to_owned(),
                "https://reshade.me/downloads/ReShade_Setup_6.8.0.exe".to_owned()
            ))
        );
        assert_eq!(setup_link("<html>nothing here</html>"), None);
        assert!(is_newer("6.10.0", "6.9.2"));
        assert!(!is_newer("6.8.0", "6.8.0"));
        assert!(!is_newer("junk", "6.8.0"));
    }

    #[test]
    fn parses_reshades_list_of_effect_packages() {
        let list = "[00]\r\nEnabled=1\r\nRequired=1\r\nPackageName=Standard effects\r\nPackageDescription=A small set\r\nInstallPath=.\\reshade-shaders\\Shaders\r\nTextureInstallPath=.\\reshade-shaders\\Textures\r\nDownloadUrl=https://github.com/crosire/reshade-shaders/archive/slim.zip\r\nRepositoryUrl=https://github.com/crosire/reshade-shaders/tree/slim\r\n\r\n\
[01]\r\nEnabled=1\r\nPackageName=SweetFX by CeeJay.dk\r\nInstallPath=.\\reshade-shaders\\Shaders\r\nDownloadUrl=https://github.com/CeeJayDK/SweetFX/archive/master.zip\r\nDenyEffectFiles=Template.fx, Other.fx\r\n\r\n\
[02]\r\nPackageName=OtisFX by Otis_Inf\r\nInstallPath=.\\reshade-shaders\\Shaders\\OtisFX\r\nDownloadUrl=https://github.com/FransBouma/OtisFX/archive/master.zip\r\nRepositoryUrl=http://example.com\r\n\r\n\
[03]\r\nPackageName=Elsewhere\r\nInstallPath=.\\reshade-shaders\\..\\..\\Windows\r\nDownloadUrl=https://github.com/x/y/archive/master.zip\r\n\r\n\
[04]\r\nPackageName=Not GitHub\r\nInstallPath=.\\reshade-shaders\\Shaders\r\nDownloadUrl=https://example.com/a.zip\r\n\r\n\
[05]\r\nPackageName=Outside\r\nInstallPath=.\\Shaders\r\nDownloadUrl=https://github.com/x/y/archive/master.zip\r\n";
        let packages = parse_packages(list);
        let names: Vec<&str> = packages.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["Standard effects", SWEETFX, "OtisFX by Otis_Inf"]);
        assert!(packages[0].required && packages[0].recommended);
        assert!(!packages[1].required && packages[1].recommended);
        assert!(!packages[2].recommended);
        assert_eq!(packages[0].install, ["reshade-shaders", "Shaders"]);
        assert_eq!(
            packages[0].texture_install.as_deref(),
            Some(&["reshade-shaders".to_owned(), "Textures".to_owned()][..])
        );
        assert_eq!(packages[1].deny, ["Template.fx", "Other.fx"]);
        assert_eq!(
            packages[2].install,
            ["reshade-shaders", "Shaders", "OtisFX"]
        );
        assert_eq!(packages[2].repository, None, "only GitHub pages are linked");
    }

    #[test]
    fn ini_values_are_read_set_and_defaulted() {
        let text = "[GENERAL]\r\nPresetPath=.\\Mine.ini\r\n\r\n[INPUT]\r\nKeyOverlay=35,0,0,0\r\n";
        assert_eq!(
            ini_get(text, "general", "presetpath").as_deref(),
            Some(".\\Mine.ini")
        );
        let set = ini_set(text, "GENERAL", "PerformanceMode", "1");
        assert_eq!(
            ini_get(&set, "GENERAL", "PerformanceMode").as_deref(),
            Some("1")
        );
        assert!(set.find("PerformanceMode").unwrap() < set.find("[INPUT]").unwrap());
        let configured = configured(text);
        assert_eq!(
            ini_get(&configured, "INPUT", "KeyOverlay").as_deref(),
            Some("35,0,0,0"),
            "kept"
        );
        assert_eq!(
            ini_get(&configured, "INPUT", "KeyEffects").as_deref(),
            Some("145,0,0,0")
        );
        assert_eq!(look_of(&configured), "own");
        let sharp = ini_set(&configured, "GENERAL", "PresetPath", &look_setting("sharp"));
        assert_eq!(look_of(&sharp), "sharp");
    }

    #[test]
    fn sliders_read_each_look_and_build_a_custom_one() {
        let value = |values: &[(&str, f64)], id: &str| {
            values
                .iter()
                .find(|(k, _)| *k == id)
                .map(|(_, v)| *v)
                .unwrap()
        };
        let vivid = tune_values(look_text("vivid"));
        assert_eq!(value(&vivid, "sharpness"), 0.4);
        assert_eq!(value(&vivid, "vibrance"), 0.25);
        assert_eq!(value(&vivid, "contrast"), 0.15);
        assert_eq!(value(&vivid, "vignette"), 0.0);
        let cinematic = tune_values(look_text("cinematic"));
        assert_eq!(value(&cinematic, "vignette"), 0.5);
        assert_eq!(value(&cinematic, "grain"), 0.15);
        assert_eq!(value(&cinematic, "saturation"), -0.1);
        assert_eq!(value(&cinematic, "sharpness"), 0.0);
        assert!(tune_values("").iter().all(|(_, v)| *v == 0.0));
        let built = custom_text(&cinematic);
        assert!(built.starts_with(
            "Techniques=Tonemap@Tonemap.fx,Curves@Curves.fx,Vignette@Vignette.fx,FilmGrain@FilmGrain.fx\r\n"
        ));
        assert_eq!(tune_values(&built), cinematic);
        assert_eq!(
            custom_text(&tune_values("")),
            "Techniques=\r\nTechniqueSorting=\r\n\r\n"
        );
        let sharpness = &ADJUSTS[0];
        assert_eq!(snapped(sharpness, 0.73), 0.75);
        assert_eq!(snapped(sharpness, 7.0), 1.0);
        assert_eq!(snapped(sharpness, -1.0), 0.0);
    }

    #[test]
    fn the_effects_reshade_could_not_compile_are_read_from_its_log() {
        let dir = temp("failed-effects");
        assert!(failed_effects(&dir).is_empty());
        fs::write(
            dir.join("ReShade.log"),
            "09:18:19:420 [41512] | ERROR | Failed to compile 'C:\\Game\\reshade-shaders\\Shaders\\SweetFX\\Tonemap.fx':\r\nC:\\Game\\Tonemap.fx(6, 1): preprocessor error: could not open included file 'ReShadeUI.fxh'\r\n09:18:19:421 [1] | ERROR | Failed to compile 'C:\\Game\\reshade-shaders\\Shaders\\SweetFX\\Curves.fx':\r\n09:18:19:422 [1] | ERROR | Failed to compile 'C:\\Game\\reshade-shaders\\Shaders\\SweetFX\\Tonemap.fx':\r\n09:18:19:430 [1] | INFO | fine\r\n",
        )
        .unwrap();
        assert_eq!(failed_effects(&dir), ["Tonemap.fx", "Curves.fx"]);
        assert!(!has_standard(&dir));
        fs::create_dir_all(dir.join(SHADERS).join("Shaders")).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(30));
        fs::write(dir.join(SHADERS).join("Shaders").join("ReShade.fxh"), b"x").unwrap();
        assert!(has_standard(&dir));
        assert!(
            failed_effects(&dir).is_empty(),
            "a log older than the repair is not shown"
        );
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn on_and_off_rename_only_the_launchers_dll() {
        let dir = temp("toggle");
        let (program, store) = (dir.join("bin"), dir.join("store"));
        fs::create_dir_all(&program).unwrap();
        let dll = fake_dll();
        install(&program, &store, "6.8.0", &dll).unwrap();
        assert!(program.join(DLL).is_file());
        let s = state(&program, &store);
        assert!(s.installed && s.on && !s.foreign && !s.missing);
        set_on(&program, &store, false).unwrap();
        assert!(!program.join(DLL).exists() && program.join(DLL_OFF).is_file());
        assert!(!state(&program, &store).on);
        set_on(&program, &store, true).unwrap();
        assert!(program.join(DLL).is_file() && !program.join(DLL_OFF).exists());
        fs::remove_file(program.join(DLL)).unwrap();
        fs::write(program.join(DLL), b"someone else's").unwrap();
        assert!(set_on(&program, &store, false).is_err());
        assert!(install(&program, &store, "6.8.0", &dll).is_err());
        assert!(state(&program, &store).foreign);
        remove(&program, &store).unwrap();
        assert_eq!(fs::read(program.join(DLL)).unwrap(), b"someone else's");
        assert!(!store.exists() && !program.join(INI).exists());
        let _ = fs::remove_dir_all(dir);
    }

    fn versioned_dll() -> Vec<u8> {
        let mut dll = fake_dll();
        dll.extend("VS_VERSION_INFO".encode_utf16().flat_map(u16::to_le_bytes));
        dll.extend([0u8; 2]);
        for word in [0xFEEF_04BDu32, 0x0001_0000, (6 << 16) | 3, 1823] {
            dll.extend(word.to_le_bytes());
        }
        dll
    }

    #[test]
    fn reads_the_version_from_the_pe_resource() {
        assert_eq!(file_version(&versioned_dll()).as_deref(), Some("6.3.0"));
        assert_eq!(file_version(&fake_dll()), None);
        let mut odd = versioned_dll();
        let at = odd.len() - 12;
        odd[at..at + 4].copy_from_slice(&7u32.to_le_bytes());
        assert_eq!(file_version(&odd), None, "not a VS_FIXEDFILEINFO");
    }

    #[test]
    fn reshade_from_another_tool_is_adopted_and_handed_back() {
        let dir = temp("adopt");
        let (program, store) = (dir.join("bin"), dir.join("store"));
        let shaders = program.join(SHADERS).join("Shaders");
        fs::create_dir_all(&shaders).unwrap();
        let dll = versioned_dll();
        fs::write(program.join(DLL), &dll).unwrap();
        fs::write(program.join(INI), "[GENERAL]\r\nPresetPath=.\\Mine.ini\r\n").unwrap();
        fs::write(shaders.join("CAS.fx"), b"theirs").unwrap();

        let s = state(&program, &store);
        assert!(s.other && !s.installed && !s.foreign && !s.adopted);
        assert_eq!(s.version.as_deref(), Some("6.3.0"));

        adopt(&program, &store).unwrap();
        let record = read_record(&store).unwrap();
        assert!(record.adopted && record.on && !record.ini);
        assert_eq!(record.version, "6.3.0");
        assert_eq!(record.dll_sha256, sha256(&dll));
        assert_eq!(record.dll_bytes, dll.len() as u64);
        assert_eq!(fs::read(store.join(FILES).join(DLL)).unwrap(), dll);
        let s = state(&program, &store);
        assert!(s.installed && s.on && s.adopted && !s.other && !s.foreign);
        assert_eq!(s.version.as_deref(), Some("6.3.0"));
        adopt(&program, &store).unwrap();
        assert_eq!(
            read_record(&store).unwrap(),
            record,
            "adopting twice changes nothing"
        );

        let package = parse_packages(
            "[01]\nPackageName=SweetFX by CeeJay.dk\nInstallPath=.\\reshade-shaders\\Shaders\nDownloadUrl=https://github.com/CeeJayDK/SweetFX/archive/master.zip\n",
        )
        .remove(0);
        let zip = dir.join("sweetfx.zip");
        fs::write(
            &zip,
            zip_of(&[
                ("SweetFX-master/Shaders/CAS.fx", b"ours"),
                ("SweetFX-master/Shaders/Vibrance.fx", b"vibrance"),
            ]),
        )
        .unwrap();
        install_package(&program, &store, &package, &zip).unwrap();
        assert_eq!(fs::read(shaders.join("CAS.fx")).unwrap(), b"theirs");
        assert!(shaders.join("Vibrance.fx").is_file());
        set_look(&program, &store, "vivid").unwrap();
        assert_eq!(state(&program, &store).look, "vivid");
        set_on(&program, &store, false).unwrap();
        assert!(!program.join(DLL).exists());

        remove(&program, &store).unwrap();
        assert_eq!(
            fs::read(program.join(DLL)).unwrap(),
            dll,
            "their ReShade stays, on"
        );
        assert_eq!(fs::read(shaders.join("CAS.fx")).unwrap(), b"theirs");
        assert!(!shaders.join("Vibrance.fx").exists());
        let ini = fs::read_to_string(program.join(INI)).unwrap();
        assert_eq!(
            ini_get(&ini, "GENERAL", "PresetPath").as_deref(),
            Some(".\\Mine.ini")
        );
        assert!(!store.exists());
        assert!(state(&program, &store).other);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn another_injector_that_mentions_reshade_is_not_taken_for_it_and_theirs_is_never_overwritten()
    {
        let dir = temp("optiscaler");
        let (program, store) = (dir.join("bin"), dir.join("store"));
        fs::create_dir_all(&program).unwrap();
        let mut opti = versioned_dll();
        opti.extend("OptiScaler".encode_utf16().flat_map(u16::to_le_bytes));
        fs::write(program.join(DLL), &opti).unwrap();
        let s = state(&program, &store);
        assert!(!s.other && !s.installed);
        assert!(adopt(&program, &store).is_err());
        assert!(!store.exists());
        let theirs = versioned_dll();
        fs::write(program.join(DLL), &theirs).unwrap();
        adopt(&program, &store).unwrap();
        assert!(install(&program, &store, "6.4.0", &versioned_dll()).is_err());
        assert_eq!(fs::read(program.join(DLL)).unwrap(), theirs);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_dxgi_that_is_not_reshade_is_never_adopted() {
        let dir = temp("not-reshade");
        let (program, store) = (dir.join("bin"), dir.join("store"));
        fs::create_dir_all(&program).unwrap();
        fs::write(program.join(DLL), b"someone else's").unwrap();
        let s = state(&program, &store);
        assert!(s.foreign && !s.other && !s.installed);
        assert!(adopt(&program, &store).is_err());
        assert!(!store.exists());
        fs::remove_file(program.join(DLL)).unwrap();
        assert!(adopt(&program, &store).is_err());
        let s = state(&program, &store);
        assert!(!s.foreign && !s.other);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn packages_looks_and_a_replaced_folder() {
        let dir = temp("packages");
        let (program, store) = (dir.join("bin"), dir.join("store"));
        fs::create_dir_all(&program).unwrap();
        fs::write(program.join("larp.exe"), b"program").unwrap();
        install(&program, &store, "6.8.0", &fake_dll()).unwrap();
        let package = parse_packages(
            "[01]\nPackageName=SweetFX by CeeJay.dk\nInstallPath=.\\reshade-shaders\\Shaders\nTextureInstallPath=.\\reshade-shaders\\Textures\nDownloadUrl=https://github.com/CeeJayDK/SweetFX/archive/master.zip\nDenyEffectFiles=Template.fx\n",
        )
        .remove(0);
        let zip = dir.join("sweetfx.zip");
        fs::write(
            &zip,
            zip_of(&[
                ("SweetFX-master/README.md", b"read me"),
                ("SweetFX-master/Shaders/CAS.fx", b"cas"),
                ("SweetFX-master/Shaders/SweetFX/Tools.fxh", b"tools"),
                ("SweetFX-master/Shaders/Template.fx", b"denied"),
                ("SweetFX-master/Shaders/evil.exe", b"never"),
                ("SweetFX-master/Textures/Noise.png", b"png"),
                ("../escape.fx", b"never"),
            ]),
        )
        .unwrap();
        install_package(&program, &store, &package, &zip).unwrap();
        let shaders = program.join(SHADERS).join("Shaders");
        assert!(shaders.join("CAS.fx").is_file());
        assert!(shaders.join("SweetFX").join("Tools.fxh").is_file());
        assert!(!shaders.join("Template.fx").exists() && !shaders.join("evil.exe").exists());
        assert!(program
            .join(SHADERS)
            .join("Textures")
            .join("Noise.png")
            .is_file());
        assert!(!dir.join("escape.fx").exists() && !program.join("README.md").exists());
        set_look(&program, &store, "sharp").unwrap();
        assert_eq!(state(&program, &store).look, "sharp");
        assert_eq!(state(&program, &store).packages, [SWEETFX]);
        assert!(
            state(&program, &store).repair,
            "SweetFX without ReShade.fxh"
        );
        assert!(state(&program, &store).performance);
        set_tune(&program, &store, "vignette", 0.42).unwrap();
        let tuned = state(&program, &store);
        assert_eq!(tuned.look, "custom");
        let tune = tuned.tune.unwrap();
        let get = |id: &str| tune.iter().find(|t| t.id == id).unwrap().value;
        assert_eq!(get("vignette"), 0.4);
        assert_eq!(get("sharpness"), 0.6, "started from the sharp look");
        assert!(
            fs::read_to_string(program.join(PRESETS).join("DVR Launcher-custom.ini"))
                .unwrap()
                .contains("Amount=-0.400000")
        );
        set_performance(&program, &store, false).unwrap();
        assert!(!state(&program, &store).performance);
        set_look(&program, &store, "vivid").unwrap();
        set_custom(
            &program,
            &store,
            &[("brightness", -0.27), ("grain", 9.0), ("nothing", 1.0)],
        )
        .unwrap();
        let shared = state(&program, &store);
        assert_eq!(shared.look, "custom");
        let tune = shared.tune.unwrap();
        let get = |id: &str| tune.iter().find(|t| t.id == id).unwrap().value;
        assert_eq!(get("brightness"), -0.25);
        assert_eq!(get("grain"), 0.5);
        assert_eq!(get("vignette"), 0.0, "only the given values are kept");
        let custom = custom_values(&program).unwrap();
        assert!(custom.contains(&("brightness", -0.25)));
        set_look(&program, &store, "own").unwrap();
        assert!(state(&program, &store).tune.is_none());
        set_look(&program, &store, "sharp").unwrap();

        fs::remove_dir_all(&program).unwrap();
        fs::create_dir_all(&program).unwrap();
        fs::write(program.join("larp.exe"), b"the new build").unwrap();
        assert!(state(&program, &store).missing);
        assert!(follow(&program, &store).is_some());
        assert!(program.join(DLL).is_file() && shaders.join("CAS.fx").is_file());
        assert_eq!(state(&program, &store).look, "sharp");
        assert!(
            follow(&program, &store).is_none(),
            "nothing to put back now"
        );

        remove_package(&program, &store, SWEETFX).unwrap();
        assert!(!shaders.join("CAS.fx").exists());
        assert_eq!(state(&program, &store).look, "none");
        remove(&program, &store).unwrap();
        let left: Vec<_> = fs::read_dir(&program)
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(left, ["larp.exe"], "only the launcher's files were removed");
        let _ = fs::remove_dir_all(dir);
    }
}
