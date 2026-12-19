use crate::dvr_mod_install::Family;
use crate::dvr_mod_recipes::{names_family, Dest, Kind, Need};
use std::time::Duration;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Entry {
    pub name: String,
    pub size: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Placed {
    pub from: Option<String>,
    pub to: Dest,
    pub rel: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Route {
    pub kind: Kind,
    pub places: Vec<Placed>,
    pub needs: Vec<Need>,
    pub run: Option<String>,
    pub dropped: Vec<String>,
}

pub(crate) const LOADERS: &[&str] = &[
    "xinput1_4.dll",
    "winmm.dll",
    "dxgi.dll",
    "version.dll",
    "dinput8.dll",
];

const CODE: &[&str] = &["dll", "asi"];
const CONFIG: &[&str] = &[
    "ini", "json", "cfg", "toml", "yaml", "yml", "txt", "xml", "dat", "bin",
];
const DOCS: &[&str] = &[
    "md", "pdf", "html", "htm", "url", "lnk", "pdb", "lib", "h", "hpp", "sha256", "sig", "c", "cc",
    "cpp", "cs", "rs", "csproj", "sln", "vcxproj",
];
const RUNTIME_DLLS: &[&str] = &[
    "python3",
    "libcrypto",
    "libssl",
    "libffi",
    "d3d12core",
    "d3d12sdklayers",
    "vcruntime",
    "msvcp",
    "qt5",
    "qt6",
    "sdl2",
    "sdl3",
    "nvngx_",
    "dxcompiler",
    "dxil",
    "libgcc",
    "libstdc++",
];
const VISE_OWN: &[&str] = &[
    "vise-luau.asi",
    "vise-menu.asi",
    "vise-mnk.asi",
    "vise-vfs.asi",
    "vise_core.dll",
    "xinput1_4.dll",
    "vise-bundle.json",
];
const JUNK: &[&str] = &[
    "__macosx",
    ".ds_store",
    "thumbs.db",
    "desktop.ini",
    ".git",
    ".github",
];
const MEANINGFUL: &[&str] = &["mods", "mod", "bin", "plugins", "scripts", "ui", "data"];
const SCRIPTS: &[&str] = &["bat", "cmd", "ps1"];

fn ext(name: &str) -> String {
    let leaf = leaf(name);
    leaf.rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default()
}

fn leaf(name: &str) -> &str {
    name.rsplit('/').next().unwrap_or(name)
}

fn is_loader(name: &str) -> bool {
    LOADERS.iter().any(|l| leaf(name).eq_ignore_ascii_case(l))
}

pub(crate) fn is_doc(name: &str) -> bool {
    let lower = leaf(name).to_ascii_lowercase();
    let stem = lower.split('.').next().unwrap_or("");
    DOCS.contains(&ext(name).as_str())
        || [
            "readme",
            "license",
            "licence",
            "changelog",
            "notice",
            "copying",
            "third-party",
            "third_party",
            "credits",
            "install",
            "how-to",
            "how_to",
            "instructions",
            "guide",
        ]
        .iter()
        .any(|w| stem.starts_with(w))
}

fn is_image(name: &str) -> bool {
    ["png", "jpg", "jpeg", "gif", "webp", "bmp", "ico", "svg"].contains(&ext(name).as_str())
}

fn runtime_dll(name: &str) -> bool {
    let lower = leaf(name).to_ascii_lowercase();
    ext(name) == "dll" && RUNTIME_DLLS.iter().any(|w| lower.starts_with(w))
}

const HELPERS: &[&str] = &[
    "python",
    "pythonw",
    "ffmpeg",
    "ffprobe",
    "node",
    "java",
    "javaw",
    "unins000",
    "crashpad_handler",
    "updater",
    "update",
    "7z",
    "curl",
    "vc_redist.x64",
];

fn app_name(name: &str) -> bool {
    let lower = leaf(name).to_ascii_lowercase();
    let stem = lower.strip_suffix(".exe").unwrap_or(&lower);
    ext(name) == "exe" && !installer_name(name) && !HELPERS.contains(&stem)
}

fn installer_name(name: &str) -> bool {
    let lower = leaf(name).to_ascii_lowercase();
    ["setup", "install", "installer"]
        .iter()
        .any(|w| lower.contains(w))
        && !lower.contains("uninstall")
}

pub(crate) fn safe(name: &str) -> Option<String> {
    let name = name.replace('\\', "/");
    if name.starts_with('/') || name.contains(':') {
        return None;
    }
    let mut parts = Vec::new();
    for part in name.split('/') {
        match part {
            "" | "." => {}
            ".." => return None,
            p => parts.push(p),
        }
    }
    (!parts.is_empty()).then(|| parts.join("/"))
}

pub(crate) fn junk(name: &str) -> bool {
    name.to_ascii_lowercase()
        .split('/')
        .any(|part| JUNK.contains(&part))
}

fn first_dir(name: &str) -> Option<&str> {
    name.split_once('/').map(|(head, _)| head)
}

fn strip<'a>(name: &'a str, prefix: &str) -> &'a str {
    if prefix.is_empty() {
        name
    } else {
        &name[prefix.len()..]
    }
}

fn common_top(files: &[(String, String)], prefix: &str) -> Option<String> {
    let mut top: Option<&str> = None;
    for (_, name) in files {
        let rest = strip(name, prefix);
        let head = first_dir(rest)?;
        match top {
            None => top = Some(head),
            Some(seen) if seen == head => {}
            Some(_) => return None,
        }
    }
    let top = top?;
    let lower = top.to_ascii_lowercase();
    (!MEANINGFUL.contains(&lower.as_str())).then(|| format!("{prefix}{top}/"))
}

const FOLDER_WORDS: &[&str] = &[
    "for", "build", "builds", "version", "port", "ports", "runner", "only", "x64", "win64",
    "windows", "mod", "mods", "and",
];

fn family_dir(dir: &str) -> Option<Family> {
    let words: Vec<String> = dir
        .to_ascii_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_owned)
        .collect();
    let plain = words.iter().all(|w| {
        FOLDER_WORDS.contains(&w.as_str())
            || w.chars().all(|c| c.is_ascii_digit())
            || [Family::Vodka, Family::Larp, Family::Victory, Family::Darner]
                .into_iter()
                .any(|f| names_family(w, f))
    });
    if !plain {
        return None;
    }
    [Family::Vodka, Family::Larp, Family::Victory, Family::Darner]
        .into_iter()
        .find(|f| names_family(dir, *f))
}

fn kin(family: Family) -> Family {
    match family {
        Family::Larp => Family::Vodka,
        Family::Vodka => Family::Larp,
        Family::Victory => Family::Darner,
        Family::Darner => Family::Victory,
    }
}

fn pick_family_dir(
    files: &[(String, String)],
    prefix: &str,
    family: Family,
) -> Result<Option<String>, String> {
    let mut dirs: Vec<(String, Family)> = Vec::new();
    for (_, name) in files {
        let rest = strip(name, prefix);
        if let Some(head) = first_dir(rest) {
            if let Some(f) = family_dir(head) {
                if !dirs.iter().any(|(d, _)| d == head) {
                    dirs.push((head.to_owned(), f));
                }
            }
        }
    }
    if dirs.is_empty() {
        return Ok(None);
    }
    let payload_outside = files.iter().any(|(_, name)| {
        let rest = strip(name, prefix);
        let in_family = first_dir(rest).is_some_and(|h| dirs.iter().any(|(d, _)| d == h));
        !in_family && CODE.contains(&ext(rest).as_str())
    });
    let own = dirs
        .iter()
        .find(|(d, _)| names_family(d, family))
        .or_else(|| dirs.iter().find(|(d, _)| names_family(d, kin(family))));
    match own {
        Some((dir, _)) => Ok(Some(format!("{prefix}{dir}/"))),
        None if payload_outside => Ok(None),
        None => Err("family".into()),
    }
}

fn need(id: &str) -> Need {
    Need {
        id: id.to_owned(),
        min: None,
    }
}

fn vise_family(family: Family) -> bool {
    matches!(family, Family::Larp | Family::Vodka)
}

pub(crate) fn raw(asset: &str, family: Family) -> Result<Route, String> {
    let name = safe(asset).filter(|n| !n.contains('/')).ok_or("unsafe")?;
    let mut route = Route {
        kind: Kind::Files,
        places: Vec::new(),
        needs: Vec::new(),
        run: None,
        dropped: Vec::new(),
    };
    let put = |to: Dest, rel: String| Placed {
        from: None,
        to,
        rel,
    };
    match ext(&name).as_str() {
        "dll" | "asi" if is_loader(&name) => route.places.push(put(Dest::Exe, name)),
        "dll" | "asi" => route.places.push(put(Dest::Mods, name)),
        "luau" if vise_family(family) => {
            route
                .places
                .push(put(Dest::Vise, format!("scripts/{name}")));
            route.needs.push(need("vise"));
        }
        "luau" => return Err("family".into()),
        "addon64" | "addon" => {
            route.places.push(put(Dest::Reshade, name));
            route.needs.push(need("reshade"));
        }
        "exe" => {
            route.kind = if installer_name(&name) {
                Kind::Installer
            } else {
                Kind::Tool
            };
            route.run = Some(name);
        }
        "7z" | "rar" | "gz" | "xz" => return Err("archive".into()),
        _ => return Err("nothing".into()),
    }
    Ok(route)
}

fn put(places: &mut Vec<Placed>, from: &str, to: Dest, rel: String) {
    places.push(Placed {
        from: Some(from.to_owned()),
        to,
        rel,
    });
}

pub(crate) fn zip(entries: &[Entry], family: Family) -> Result<Route, String> {
    let mut files: Vec<(String, String)> = Vec::new();
    for e in entries {
        if e.name.ends_with('/') || e.name.ends_with('\\') {
            continue;
        }
        let clean = safe(&e.name).ok_or("unsafe")?;
        if junk(&clean) {
            continue;
        }
        files.push((e.name.clone(), clean));
    }
    if files.is_empty() {
        return Err("nothing".into());
    }
    let mut prefix = String::new();
    for _ in 0..4 {
        if let Some(top) = common_top(&files, &prefix) {
            prefix = top;
            continue;
        }
        match pick_family_dir(&files, &prefix, family)? {
            Some(dir) => {
                files.retain(|(_, name)| name.starts_with(&dir));
                prefix = dir;
            }
            None => break,
        }
    }
    let rels: Vec<(String, String)> = files
        .iter()
        .map(|(orig, name)| (orig.clone(), strip(name, &prefix).to_owned()))
        .filter(|(_, rel)| !rel.is_empty())
        .collect();
    let top_is = |rel: &str, dir: &str| first_dir(rel).is_some_and(|h| h.eq_ignore_ascii_case(dir));
    let has_dir = |dir: &str| rels.iter().any(|(_, r)| top_is(r, dir));
    let code_anywhere = rels.iter().any(|(_, r)| CODE.contains(&ext(r).as_str()));
    let vise_payload = rels.iter().any(|(_, r)| {
        (top_is(r, "plugins") && ext(r) == "asi") || (top_is(r, "scripts") && ext(r) == "luau")
    });
    let mut places: Vec<Placed> = Vec::new();
    let mut dropped: Vec<String> = Vec::new();
    let mut needs: Vec<Need> = Vec::new();
    let mut kind = Kind::Files;
    let mut run = None;
    if has_dir("mods") || has_dir("mod") {
        for (orig, rel) in &rels {
            let (head, rest) = rel.split_once('/').unwrap_or(("", rel));
            match head.to_ascii_lowercase().as_str() {
                "mods" | "mod"
                    if !SCRIPTS.contains(&ext(rest).as_str())
                        && !(first_dir(rest).is_none() && (is_doc(rest) || ext(rest) == "exe")) =>
                {
                    put(&mut places, orig, Dest::Mods, rest.to_owned())
                }
                "bin" if is_loader(rest) || CODE.contains(&ext(rest).as_str()) => {
                    put(&mut places, orig, Dest::Exe, rest.to_owned())
                }
                "plugins" | "scripts" if vise_family(family) => {
                    put(&mut places, orig, Dest::Vise, rel.clone())
                }
                "" if is_loader(rel) => put(&mut places, orig, Dest::Exe, rel.clone()),
                "" if CODE.contains(&ext(rel).as_str()) => {
                    put(&mut places, orig, Dest::Root, rel.clone())
                }
                _ => dropped.push(rel.clone()),
            }
        }
        if places.iter().any(|p| p.to == Dest::Vise) {
            needs.push(need("vise"));
        }
    } else if vise_payload {
        if !vise_family(family) {
            return Err("family".into());
        }
        for (orig, rel) in &rels {
            if first_dir(rel).is_none() {
                match ext(rel).as_str() {
                    "asi" => put(&mut places, orig, Dest::Vise, format!("plugins/{rel}")),
                    "luau" => put(&mut places, orig, Dest::Vise, format!("scripts/{rel}")),
                    _ => dropped.push(rel.clone()),
                }
            } else if [
                "docs", "src", "tests", "examples", "sdk", "licenses", "license",
            ]
            .iter()
            .any(|d| top_is(rel, d))
                || VISE_OWN
                    .iter()
                    .any(|own| leaf(rel).eq_ignore_ascii_case(own))
                || is_doc(rel)
            {
                dropped.push(rel.clone());
            } else {
                put(&mut places, orig, Dest::Vise, rel.clone());
            }
        }
        needs.push(need("vise"));
    } else if code_anywhere
        && !rels.iter().any(|(_, r)| ext(r) == "asi")
        && rels.iter().any(|(_, r)| {
            app_name(r) && (first_dir(r).is_none() || rels.iter().any(|(_, d)| runtime_dll(d)))
        })
    {
        let app = rels
            .iter()
            .filter(|(_, r)| app_name(r))
            .min_by_key(|(_, r)| (r.matches('/').count(), r.len()));
        if let Some((orig, _)) = app {
            kind = Kind::Tool;
            run = Some(orig.clone());
        }
    } else if code_anywhere
        && rels.iter().any(|(_, r)| runtime_dll(r))
        && !rels.iter().any(|(_, r)| ext(r) == "asi")
    {
        return Err("nothing".into());
    } else if code_anywhere {
        let mut base: Option<String> = None;
        for (_, rel) in rels
            .iter()
            .filter(|(_, r)| CODE.contains(&ext(r).as_str()) && !is_loader(r))
        {
            let dir = rel
                .rsplit_once('/')
                .map(|(d, _)| format!("{d}/"))
                .unwrap_or_default();
            base = Some(match base {
                None => dir,
                Some(seen) => shared_dir(&seen, &dir),
            });
        }
        let base = base.unwrap_or_default();
        for (orig, rel) in &rels {
            let kind_of = ext(rel);
            if is_loader(rel) && (first_dir(rel).is_none() || top_is(rel, "bin")) {
                put(&mut places, orig, Dest::Exe, leaf(rel).to_owned());
                continue;
            }
            let Some(inner) = rel.strip_prefix(&base) else {
                dropped.push(rel.clone());
                continue;
            };
            let loose = first_dir(inner).is_none();
            let keep = CODE.contains(&kind_of.as_str())
                || (!loose
                    && !is_doc(inner)
                    && !SCRIPTS.contains(&kind_of.as_str())
                    && kind_of != "exe")
                || (loose && CONFIG.contains(&kind_of.as_str()) && !is_doc(inner));
            if keep && !(loose && is_image(inner)) {
                put(&mut places, orig, Dest::Mods, inner.to_owned());
            } else {
                dropped.push(rel.clone());
            }
        }
    } else if rels.iter().any(|(_, r)| ext(r) == "luau") {
        if !vise_family(family) {
            return Err("family".into());
        }
        for (orig, rel) in &rels {
            if ext(rel) == "luau" && !["tests", "examples", "src"].iter().any(|d| top_is(rel, d)) {
                put(&mut places, orig, Dest::Vise, format!("scripts/{rel}"));
            } else {
                dropped.push(rel.clone());
            }
        }
        needs.push(need("vise"));
    } else if rels
        .iter()
        .any(|(_, r)| matches!(ext(r).as_str(), "addon64" | "addon"))
    {
        for (orig, rel) in &rels {
            if matches!(ext(rel).as_str(), "addon64" | "addon") {
                put(&mut places, orig, Dest::Reshade, leaf(rel).to_owned());
            } else {
                dropped.push(rel.clone());
            }
        }
        needs.push(need("reshade"));
    } else {
        let programs: Vec<&(String, String)> = rels
            .iter()
            .filter(|(_, r)| ext(r) == "exe" || SCRIPTS.contains(&ext(r).as_str()))
            .collect();
        let chosen = programs
            .iter()
            .filter(|(_, r)| installer_name(r))
            .min_by_key(|(_, r)| (r.matches('/').count(), ext(r) != "exe"))
            .or_else(|| {
                programs
                    .iter()
                    .filter(|(_, r)| app_name(r))
                    .min_by_key(|(_, r)| r.matches('/').count())
            });
        let Some((orig, rel)) = chosen else {
            return Err("nothing".into());
        };
        kind = if installer_name(rel) || SCRIPTS.contains(&ext(rel).as_str()) {
            Kind::Installer
        } else {
            Kind::Tool
        };
        run = Some(orig.clone());
    }
    let kerosene_addon = rels
        .iter()
        .any(|(_, r)| format!("/{}", r.to_ascii_lowercase()).contains("/kerosene/addons/"));
    if kerosene_addon && !needs.iter().any(|n| n.id == "kerosene") {
        needs.push(need("kerosene"));
    }
    let mut route = Route {
        kind,
        places,
        needs,
        run,
        dropped,
    };
    hand_vicehook_to_its_own_recipe(&mut route);
    if route.kind == Kind::Files && route.places.is_empty() {
        return Err("nothing".into());
    }
    Ok(route)
}

fn shared_dir(a: &str, b: &str) -> String {
    let mut out = String::new();
    for (x, y) in a.split_inclusive('/').zip(b.split_inclusive('/')) {
        if x.eq_ignore_ascii_case(y) && x.ends_with('/') {
            out.push_str(x);
        } else {
            break;
        }
    }
    out
}

fn hand_vicehook_to_its_own_recipe(route: &mut Route) {
    let bundled = route.places.iter().any(|p| {
        matches!(p.to, Dest::Mods | Dest::Exe | Dest::Root)
            && leaf(&p.rel).eq_ignore_ascii_case("ViceHook.dll")
    });
    if !bundled {
        return;
    }
    let drop = |p: &Placed| {
        let name = leaf(&p.rel);
        name.eq_ignore_ascii_case("ViceHook.dll")
            || name.eq_ignore_ascii_case("ViceMenu.asi")
            || (p.to == Dest::Exe && name.eq_ignore_ascii_case("xinput1_4.dll"))
    };
    let (gone, kept): (Vec<Placed>, Vec<Placed>) = route.places.drain(..).partition(|p| drop(p));
    route.places = kept;
    route.dropped.extend(gone.into_iter().map(|p| p.rel));
    if !route.needs.iter().any(|n| n.id == "vicehook") {
        route.needs.push(need("vicehook"));
    }
}

pub(crate) fn needs_in_binary(bytes: &[u8]) -> Vec<Need> {
    let lower: Vec<u8> = bytes.iter().map(u8::to_ascii_lowercase).collect();
    let has = |text: &str| {
        let needle = text.as_bytes();
        lower.windows(needle.len()).any(|w| w == needle)
    };
    [
        ("vicehook.dll", "vicehook"),
        ("vise_core.dll", "vise"),
        ("viper_core.dll", "viper"),
        ("scripthookvi.dll", "scripthookvi"),
    ]
    .into_iter()
    .filter(|(text, _)| has(text))
    .map(|(_, id)| need(id))
    .collect()
}

pub(crate) fn central_directory(
    tail: &[u8],
    start: u64,
) -> Result<(u64, u64, Option<Vec<Entry>>), String> {
    let eocd = tail
        .windows(4)
        .rposition(|w| w == b"PK\x05\x06")
        .ok_or("no end record")?;
    let read16 = |b: &[u8], at: usize| -> Option<u64> {
        b.get(at..at + 2)
            .map(|s| u16::from_le_bytes([s[0], s[1]]) as u64)
    };
    let read32 = |b: &[u8], at: usize| -> Option<u64> {
        b.get(at..at + 4)
            .map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]) as u64)
    };
    let read64 = |b: &[u8], at: usize| -> Option<u64> {
        b.get(at..at + 8)
            .map(|s| u64::from_le_bytes(s.try_into().unwrap_or([0; 8])))
    };
    let mut count = read16(tail, eocd + 10).ok_or("short")?;
    let mut size = read32(tail, eocd + 12).ok_or("short")?;
    let mut offset = read32(tail, eocd + 16).ok_or("short")?;
    if count == 0xFFFF || size == 0xFFFF_FFFF || offset == 0xFFFF_FFFF {
        let locator = tail[..eocd]
            .windows(4)
            .rposition(|w| w == b"PK\x06\x07")
            .ok_or("no zip64 locator")?;
        let at = read64(tail, locator + 8).ok_or("short")?;
        let at = at.checked_sub(start).ok_or("zip64 record outside")? as usize;
        if tail.get(at..at + 4) != Some(b"PK\x06\x06") {
            return Err("bad zip64 record".into());
        }
        count = read64(tail, at + 32).ok_or("short")?;
        size = read64(tail, at + 40).ok_or("short")?;
        offset = read64(tail, at + 48).ok_or("short")?;
    }
    if count > 200_000 || size > 64 << 20 {
        return Err("too many entries".into());
    }
    if offset < start {
        return Ok((offset, size, None));
    }
    let from = (offset - start) as usize;
    let cd = tail
        .get(from..from + size as usize)
        .ok_or("short directory")?;
    Ok((offset, size, Some(parse_directory(cd)?)))
}

pub(crate) fn parse_directory(cd: &[u8]) -> Result<Vec<Entry>, String> {
    let mut out = Vec::new();
    let mut at = 0usize;
    while at + 46 <= cd.len() && &cd[at..at + 4] == b"PK\x01\x02" {
        let u16_at = |p: usize| u16::from_le_bytes([cd[p], cd[p + 1]]) as usize;
        let mut size =
            u32::from_le_bytes([cd[at + 24], cd[at + 25], cd[at + 26], cd[at + 27]]) as u64;
        let (name_len, extra_len, note_len) = (u16_at(at + 28), u16_at(at + 30), u16_at(at + 32));
        let name_end = at + 46 + name_len;
        let extra_end = name_end + extra_len;
        if extra_end + note_len > cd.len() {
            return Err("short entry".into());
        }
        let name = String::from_utf8_lossy(&cd[at + 46..name_end]).into_owned();
        if size == 0xFFFF_FFFF {
            let mut p = name_end;
            while p + 4 <= extra_end {
                let id = u16_at(p);
                let len = u16_at(p + 2);
                if id == 1 && p + 12 <= extra_end {
                    size = u64::from_le_bytes(cd[p + 4..p + 12].try_into().unwrap_or([0; 8]));
                    break;
                }
                p += 4 + len;
            }
        }
        out.push(Entry { name, size });
        at = extra_end + note_len;
    }
    Ok(out)
}

const TAIL: u64 = 256 << 10;

fn ranged(url: &str, from: u64, to: u64) -> Option<Vec<u8>> {
    let response = crate::net::agent()
        .get(url)
        .set("User-Agent", crate::brand::USER_AGENT)
        .set("Range", &format!("bytes={from}-{to}"))
        .timeout(Duration::from_secs(60))
        .call()
        .ok()?;
    if response.status() != 206 {
        return None;
    }
    crate::net::capped(response, (to - from + 1).min(64 << 20)).ok()
}

pub(crate) fn list_remote(urls: &[String], size: u64) -> Option<Vec<Entry>> {
    if size < 22 {
        return None;
    }
    urls.iter().find_map(|url| {
        let start = size.saturating_sub(TAIL);
        let tail = ranged(url, start, size - 1)?;
        if tail.len() as u64 != size - start {
            return None;
        }
        match central_directory(&tail, start).ok()? {
            (_, _, Some(list)) => Some(list),
            (offset, length, None) => {
                let cd = ranged(url, offset, offset + length - 1)?;
                parse_directory(&cd).ok()
            }
        }
    })
}

pub(crate) fn list_local(path: &std::path::Path) -> Result<Vec<Entry>, String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| format!("not a zip ({e})"))?;
    let mut out = Vec::with_capacity(zip.len());
    for i in 0..zip.len() {
        let entry = zip.by_index_raw(i).map_err(|e| e.to_string())?;
        out.push(Entry {
            name: entry.name().map_err(|e| e.to_string())?.to_string(),
            size: entry.size(),
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(names: &[&str]) -> Vec<Entry> {
        names
            .iter()
            .map(|n| Entry {
                name: (*n).to_owned(),
                size: 10,
            })
            .collect()
    }

    fn placed(route: &Route) -> Vec<(Dest, String)> {
        let mut out: Vec<(Dest, String)> =
            route.places.iter().map(|p| (p.to, p.rel.clone())).collect();
        out.sort();
        out
    }

    #[test]
    fn a_kerosene_addon_in_the_download_needs_kerosene_first() {
        let heavy = zip(
            &list(&[
                "HeavyWeight.asi",
                "Kerosene/addons/heavy-weight/addon.json",
                "Kerosene/addons/heavy-weight/presets.json",
                "README.md",
            ]),
            Family::Vodka,
        )
        .unwrap();
        assert_eq!(
            placed(&heavy),
            [
                (Dest::Mods, "HeavyWeight.asi".to_owned()),
                (
                    Dest::Mods,
                    "Kerosene/addons/heavy-weight/addon.json".to_owned()
                ),
                (
                    Dest::Mods,
                    "Kerosene/addons/heavy-weight/presets.json".to_owned()
                ),
            ]
        );
        let ids: Vec<&str> = heavy.needs.iter().map(|n| n.id.as_str()).collect();
        assert_eq!(ids, ["kerosene"]);
        let plain = zip(&list(&["Other.asi", "Other/settings.json"]), Family::Vodka).unwrap();
        assert!(plain.needs.is_empty());
        let named = zip(&list(&["KeroseneAddons.asi"]), Family::Vodka).unwrap();
        assert!(named.needs.is_empty());
    }

    #[test]
    fn a_single_file_goes_where_its_kind_belongs() {
        let r = raw("NoVignette.asi", Family::Larp).unwrap();
        assert_eq!(placed(&r), [(Dest::Mods, "NoVignette.asi".into())]);
        let r = raw("dxgi.dll", Family::Larp).unwrap();
        assert_eq!(placed(&r), [(Dest::Exe, "dxgi.dll".into())]);
        let r = raw("nofilter.luau", Family::Vodka).unwrap();
        assert_eq!(placed(&r), [(Dest::Vise, "scripts/nofilter.luau".into())]);
        assert_eq!(r.needs[0].id, "vise");
        assert_eq!(raw("nofilter.luau", Family::Victory).unwrap_err(), "family");
        let r = raw("larp-hdr.addon64", Family::Vodka).unwrap();
        assert_eq!(placed(&r), [(Dest::Reshade, "larp-hdr.addon64".into())]);
        assert_eq!(r.needs[0].id, "reshade");
        let r = raw("Trainer.exe", Family::Larp).unwrap();
        assert_eq!(
            (r.kind, r.run.as_deref()),
            (Kind::Tool, Some("Trainer.exe"))
        );
        let r = raw("MyMod-Setup.exe", Family::Larp).unwrap();
        assert_eq!(r.kind, Kind::Installer);
        assert_eq!(raw("mod.7z", Family::Larp).unwrap_err(), "archive");
        assert_eq!(raw("../evil.dll", Family::Larp).unwrap_err(), "unsafe");
    }

    #[test]
    fn a_zip_with_a_mods_folder_lands_in_the_ports_mods_and_its_loader_beside_the_program() {
        let r = zip(
            &list(&[
                "radio-subtitles/",
                "radio-subtitles/bin/xinput1_4.dll",
                "radio-subtitles/mods/ViceHook.dll",
                "radio-subtitles/mods/radio_subs.asi",
                "radio-subtitles/mods/radio_subs/fonts/a.ttf",
                "radio-subtitles/README.md",
            ]),
            Family::Larp,
        )
        .unwrap();
        assert_eq!(
            placed(&r),
            [
                (Dest::Mods, "radio_subs.asi".into()),
                (Dest::Mods, "radio_subs/fonts/a.ttf".into()),
            ]
        );
        assert!(
            r.needs.iter().any(|n| n.id == "vicehook"),
            "bundled ViceHook is left to its own recipe"
        );
        assert!(r.dropped.contains(&"ViceHook.dll".to_string()));
        assert_eq!(
            r.places[0].from.as_deref(),
            Some("radio-subtitles/mods/radio_subs.asi")
        );
        let r = zip(
            &list(&["mods/x3vice.dll", "mods/x3vice.ini", "bin/winmm.dll"]),
            Family::Vodka,
        )
        .unwrap();
        assert_eq!(
            placed(&r),
            [
                (Dest::Exe, "winmm.dll".into()),
                (Dest::Mods, "x3vice.dll".into()),
                (Dest::Mods, "x3vice.ini".into()),
            ]
        );
    }

    #[test]
    fn a_vise_bundle_lands_in_the_vise_folder() {
        let emotes = list(&[
            "plugins/vi-emotes-pose.asi",
            "scripts/vi_emotes.luau",
            "scripts/lib/vi_emotes_rdr.luau",
            "scripts/vi_emotes/poses/a.vian",
            "README.md",
        ]);
        let r = zip(&emotes, Family::Vodka).unwrap();
        assert_eq!(
            placed(&r),
            [
                (Dest::Vise, "plugins/vi-emotes-pose.asi".into()),
                (Dest::Vise, "scripts/lib/vi_emotes_rdr.luau".into()),
                (Dest::Vise, "scripts/vi_emotes.luau".into()),
                (Dest::Vise, "scripts/vi_emotes/poses/a.vian".into()),
            ]
        );
        assert_eq!(r.needs[0].id, "vise");
        assert_eq!(zip(&emotes, Family::Darner).unwrap_err(), "family");
        let luau = list(&["NoFilter-1.0/nofilter.luau", "NoFilter-1.0/README.md"]);
        let r = zip(&luau, Family::Larp).unwrap();
        assert_eq!(placed(&r), [(Dest::Vise, "scripts/nofilter.luau".into())]);
    }

    #[test]
    fn loose_mod_files_keep_their_own_folders_and_leave_the_docs() {
        let r = zip(
            &list(&[
                "PandaMart-5.2.1/",
                "PandaMart-5.2.1/pandamart.dll",
                "PandaMart-5.2.1/pandamart.ini",
                "PandaMart-5.2.1/pandamart/photos/car1.jpg",
                "PandaMart-5.2.1/README.txt",
                "PandaMart-5.2.1/LICENSE",
                "PandaMart-5.2.1/preview.png",
                "PandaMart-5.2.1/install.bat",
            ]),
            Family::Vodka,
        )
        .unwrap();
        assert_eq!(
            placed(&r),
            [
                (Dest::Mods, "pandamart.dll".into()),
                (Dest::Mods, "pandamart.ini".into()),
                (Dest::Mods, "pandamart/photos/car1.jpg".into()),
            ]
        );
        assert_eq!(r.kind, Kind::Files);
        let r = zip(
            &list(&["release/x64/Mod.asi", "release/x64/Mod.ini", "src/main.cpp"]),
            Family::Larp,
        )
        .unwrap();
        assert_eq!(
            placed(&r),
            [
                (Dest::Mods, "Mod.asi".into()),
                (Dest::Mods, "Mod.ini".into())
            ]
        );
    }

    #[test]
    fn per_port_folders_pick_the_ports_own() {
        let swap = list(&[
            "for-CNF/winmm.dll",
            "for-VODKA/protagonist-swap.dll",
            "for-Darner/protagonist-swap.dll",
            "README.md",
        ]);
        assert_eq!(
            placed(&zip(&swap, Family::Vodka).unwrap()),
            [(Dest::Mods, "protagonist-swap.dll".into())]
        );
        assert_eq!(
            placed(&zip(&swap, Family::Larp).unwrap()),
            [(Dest::Exe, "winmm.dll".into())]
        );
        assert_eq!(
            placed(&zip(&swap, Family::Victory).unwrap()),
            [(Dest::Mods, "protagonist-swap.dll".into())]
        );
        let only_larp = list(&["larp/mods/a.asi", "README.md"]);
        assert_eq!(
            placed(&zip(&only_larp, Family::Vodka).unwrap()),
            [(Dest::Mods, "a.asi".into())]
        );
        assert_eq!(zip(&only_larp, Family::Darner).unwrap_err(), "family");
    }

    #[test]
    fn a_zip_with_only_a_program_runs_it() {
        let r = zip(
            &list(&["Pack/Setup_Mod.bat", "Pack/tools/ui.ps1", "Pack/data/a.bin"]),
            Family::Larp,
        )
        .unwrap();
        assert_eq!(
            (r.kind, r.run.as_deref()),
            (Kind::Installer, Some("Pack/Setup_Mod.bat"))
        );
        let r = zip(
            &list(&[
                "mod/vicky.asi",
                "mod/winmm.dll",
                "mod/README.txt",
                "mod/install.bat",
            ]),
            Family::Larp,
        )
        .unwrap();
        assert_eq!(
            placed(&r),
            [
                (Dest::Mods, "vicky.asi".into()),
                (Dest::Mods, "winmm.dll".into())
            ]
        );
        let r = zip(&list(&["Tool/Tool.exe", "Tool/readme.txt"]), Family::Larp).unwrap();
        assert_eq!(
            (r.kind, r.run.as_deref()),
            (Kind::Tool, Some("Tool/Tool.exe"))
        );
        assert_eq!(
            zip(&list(&["docs/a.md"]), Family::Larp).unwrap_err(),
            "nothing"
        );
        assert_eq!(
            zip(&list(&["../x.dll"]), Family::Larp).unwrap_err(),
            "unsafe"
        );
        assert_eq!(
            zip(&list(&["__MACOSX/._a.asi", "a.asi"]), Family::Larp)
                .unwrap()
                .places
                .len(),
            1
        );
    }

    #[test]
    fn an_app_with_its_own_runtime_never_lands_in_the_mods_folder() {
        let r = zip(
            &list(&[
                "SaveGarage/SaveGarage.exe",
                "SaveGarage/python3.dll",
                "SaveGarage/libcrypto-3.dll",
            ]),
            Family::Larp,
        )
        .unwrap();
        assert_eq!(
            (r.kind, r.run.as_deref()),
            (Kind::Tool, Some("SaveGarage/SaveGarage.exe"))
        );
        assert!(r.places.is_empty());
        let r = zip(
            &list(&[
                "Pocket.exe",
                "bin/D3D12/D3D12Core.dll",
                "bin/dlss/nvngx_dlss.dll",
            ]),
            Family::Vodka,
        )
        .unwrap();
        assert_eq!(r.kind, Kind::Tool);
        assert_eq!(
            zip(
                &list(&["runtime/python3.dll", "runtime/x.dll"]),
                Family::Larp
            )
            .unwrap_err(),
            "nothing"
        );
        let r = zip(
            &list(&["Pack/Mod.asi", "Pack/Configurator.exe"]),
            Family::Larp,
        )
        .unwrap();
        assert_eq!(
            placed(&r),
            [(Dest::Mods, "Mod.asi".into())],
            "an .asi mod with a helper program is still a mod"
        );
        let r = zip(
            &list(&["Riptide/bin/ViceHook.dll", "Riptide/mods/Riptide.asi"]),
            Family::Larp,
        )
        .unwrap();
        assert_eq!(placed(&r), [(Dest::Mods, "Riptide.asi".into())]);
        assert!(r.needs.iter().any(|n| n.id == "vicehook"));
        let r = zip(
            &list(&[
                "plugins/Police.asi",
                "plugins/vise-luau.asi",
                "licenses/VISE.txt",
                "scripts/police.luau",
            ]),
            Family::Vodka,
        )
        .unwrap();
        assert_eq!(
            placed(&r),
            [
                (Dest::Vise, "plugins/Police.asi".into()),
                (Dest::Vise, "scripts/police.luau".into())
            ]
        );
        let r = zip(
            &list(&[
                "Pack/Mod.dll",
                "Pack/setup/Setup.cs",
                "Pack/assets/logo.png",
            ]),
            Family::Larp,
        )
        .unwrap();
        assert_eq!(
            placed(&r),
            [
                (Dest::Mods, "Mod.dll".into()),
                (Dest::Mods, "assets/logo.png".into())
            ]
        );
    }

    #[test]
    fn a_mod_that_calls_into_a_loader_needs_it() {
        let mut bytes = b"MZ....KERNEL32.dll\0ViceHook.dll\0".to_vec();
        bytes.extend_from_slice(b"\0vise_core.DLL\0");
        let ids: Vec<String> = needs_in_binary(&bytes).into_iter().map(|n| n.id).collect();
        assert_eq!(ids, ["vicehook", "vise"]);
        assert!(needs_in_binary(b"MZ plain").is_empty());
    }

    #[test]
    fn the_zip_directory_is_read_from_its_tail() {
        let dir = std::env::temp_dir().join(format!("dvr-route-cd-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("a.zip");
        {
            use std::io::Write;
            let mut w = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
            let o = zip::write::SimpleFileOptions::default();
            for (name, len) in [("top/mods/a.asi", 3000usize), ("top/README.md", 10)] {
                w.start_file(name, o).unwrap();
                w.write_all(&vec![1u8; len]).unwrap();
            }
            w.finish().unwrap();
        }
        let bytes = std::fs::read(&path).unwrap();
        let start = 10u64;
        let (_, _, found) = central_directory(&bytes[start as usize..], start).unwrap();
        let found = found.unwrap();
        assert_eq!(
            found,
            [
                Entry {
                    name: "top/mods/a.asi".into(),
                    size: 3000
                },
                Entry {
                    name: "top/README.md".into(),
                    size: 10
                },
            ]
        );
        assert_eq!(list_local(&path).unwrap(), found);
        let tiny = &bytes[bytes.len() - 30..];
        let (offset, size, none) = central_directory(tiny, bytes.len() as u64 - 30).unwrap();
        assert!(none.is_none());
        assert_eq!(
            parse_directory(&bytes[offset as usize..(offset + size) as usize]).unwrap(),
            found
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
