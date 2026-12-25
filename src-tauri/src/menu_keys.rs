use crate::dvr_mod_install::{Family, Port};
use crate::dvr_mod_recipes::Dest;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const VICEMENU: &str = "ViceMenu";
const KEROSENE: &str = "Kerosene";
const VISE_MENU: &str = "VISE Menu";
const VICEHOOK: &str = "ViceHook";
const RELOAD_FREE: &[(&str, &str)] = &[("PAUSE", "0x13"), ("F13", "0x7C")];

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct MenuKey {
    pub name: &'static str,
    pub key: String,
    pub moved_from: Option<String>,
    pub clash: Option<&'static str>,
    pub role: &'static str,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Menu {
    pub name: &'static str,
    pub key: String,
    pub settings: Option<PathBuf>,
    pub busy: Vec<String>,
}

const VICEMENU_KEYS: &[&str] = &[
    "NUMPAD8", "NUMPAD2", "NUMPAD4", "NUMPAD6", "NUMPAD5", "NUMPAD0", "MULTIPLY", "DIVIDE", "UP",
    "DOWN", "LEFT", "RIGHT", "RETURN", "BACK", "END", "HOME", "INSERT",
];

pub(crate) fn kerosene_default(family: Family) -> &'static str {
    match family {
        Family::Larp | Family::Vodka => "F4",
        Family::Mandy => "F6",
        Family::Victory => "F7",
        Family::Darner => "F6",
    }
}

pub(crate) fn free_keys(family: Family) -> &'static [&'static str] {
    match family {
        Family::Larp | Family::Vodka | Family::Mandy => &["NEXT", "PRIOR", "F13"],
        Family::Victory => &["NEXT", "PRIOR", "F8", "F9"],
        Family::Darner => &["NEXT", "PRIOR", "F9", "F5"],
    }
}

pub(crate) fn key_name(value: &str) -> Option<String> {
    let v = value.trim().to_ascii_uppercase();
    let function = v
        .strip_prefix('F')
        .and_then(|n| n.parse::<u8>().ok())
        .is_some_and(|n| (1..=24).contains(&n));
    let single = v.len() == 1 && v.chars().all(|c| c.is_ascii_alphanumeric());
    let named = [
        "INSERT", "DELETE", "HOME", "END", "PRIOR", "NEXT", "PAGEUP", "PAGEDOWN", "SPACE", "TAB",
        "RETURN", "BACK", "UP", "DOWN", "LEFT", "RIGHT", "MULTIPLY", "ADD", "SUBTRACT", "DIVIDE",
        "DECIMAL",
    ]
    .contains(&v.as_str());
    let v = match v.as_str() {
        "PAGEUP" => "PRIOR".to_owned(),
        "PAGEDOWN" => "NEXT".to_owned(),
        _ => v,
    };
    let numpad = v
        .strip_prefix("NUMPAD")
        .is_some_and(|n| n.len() == 1 && n.chars().all(|c| c.is_ascii_digit()));
    (function || single || named || numpad).then_some(v)
}

fn section_of(line: &str) -> Option<String> {
    let t = line.trim();
    t.strip_prefix('[')
        .and_then(|rest| rest.strip_suffix(']'))
        .map(|name| name.trim().to_ascii_lowercase())
}

pub(crate) fn read_ini(text: &str, section: &str, key: &str) -> Option<String> {
    let mut inside = section.is_empty();
    for line in text.lines() {
        if let Some(name) = section_of(line) {
            inside = name == section;
            continue;
        }
        let t = line.trim();
        if !inside || t.starts_with(';') || t.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = t.split_once('=') {
            if k.trim().eq_ignore_ascii_case(key) {
                return Some(v.trim().to_owned());
            }
        }
    }
    None
}

pub(crate) fn write_ini(text: &str, section: &str, key: &str, value: &str) -> String {
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    let mut inside = false;
    let mut header: Option<usize> = None;
    let mut end_of_section: Option<usize> = None;
    for (i, line) in lines.iter().enumerate() {
        if let Some(name) = section_of(line) {
            if inside && end_of_section.is_none() {
                end_of_section = Some(i);
            }
            inside = name == section;
            if inside && header.is_none() {
                header = Some(i);
            }
            continue;
        }
        let t = line.trim();
        if inside && !t.starts_with(';') && !t.starts_with('#') {
            if let Some((k, _)) = t.split_once('=') {
                if k.trim().eq_ignore_ascii_case(key) {
                    lines[i] = format!("{key}={value}");
                    return lines.join(newline) + newline;
                }
            }
        }
    }
    match header {
        Some(at) => {
            let mut insert = end_of_section.unwrap_or(lines.len());
            while insert > at + 1 && lines[insert - 1].trim().is_empty() {
                insert -= 1;
            }
            lines.insert(insert, format!("{key}={value}"));
        }
        None => {
            if lines.last().is_some_and(|l| !l.trim().is_empty()) {
                lines.push(String::new());
            }
            lines.push(format!("[{section}]"));
            lines.push(format!("{key}={value}"));
        }
    }
    lines.join(newline) + newline
}

fn read_small(path: &Path) -> Option<String> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > 1 << 20 {
        return None;
    }
    std::fs::read_to_string(path).ok()
}

pub(crate) fn vicemenu_busy(text: &str) -> Vec<String> {
    let mut out: Vec<String> = VICEMENU_KEYS.iter().map(|k| (*k).to_owned()).collect();
    let mut section = String::new();
    for line in text.lines() {
        if let Some(name) = section_of(line) {
            section = name;
            continue;
        }
        let t = line.trim();
        let Some((k, v)) = t.split_once('=') else {
            continue;
        };
        let found = match section.as_str() {
            "keys" if !k.trim().eq_ignore_ascii_case("open") => key_name(v),
            "hotkeys" => key_name(k),
            _ => None,
        };
        if let Some(key) = found.filter(|f| !out.contains(f)) {
            out.push(key);
        }
    }
    out
}

pub(crate) fn menus_on(port: &Port) -> Vec<Menu> {
    let mut out = Vec::new();
    if let Some(mods) = port.dir(Dest::Mods) {
        if mods.join("ViceMenu.asi").is_file() {
            let ini = mods.join("ViceMenu.ini");
            let text = read_small(&ini).unwrap_or_default();
            let key = read_ini(&text, "keys", "open")
                .and_then(|k| key_name(&k))
                .unwrap_or_else(|| "F4".to_owned());
            out.push(Menu {
                name: VICEMENU,
                key,
                settings: Some(ini),
                busy: vicemenu_busy(&text),
            });
        }
        let kerosene = mods.join("Kerosene");
        if kerosene.is_dir() {
            let key = read_small(&kerosene.join("settings.ini"))
                .and_then(|t| read_ini(&t, "", "menu_key"))
                .and_then(|k| key_name(&k))
                .unwrap_or_else(|| kerosene_default(port.family).to_owned());
            out.push(Menu {
                name: KEROSENE,
                key,
                settings: None,
                busy: Vec::new(),
            });
        }
    }
    if let Some(vise) = port.dir(Dest::Vise) {
        if vise.join("plugins").join("vise-menu.asi").is_file() {
            out.push(Menu {
                name: VISE_MENU,
                key: "Insert".to_owned(),
                settings: None,
                busy: Vec::new(),
            });
        }
    }
    out
}

pub(crate) fn new_key(menus: &[Menu], family: Family) -> Option<(usize, String)> {
    let at = menus.iter().position(|m| m.settings.is_some())?;
    let mine = &menus[at].key;
    let taken = |k: &str| {
        menus
            .iter()
            .enumerate()
            .any(|(i, m)| i != at && m.key.eq_ignore_ascii_case(k))
    };
    if !taken(mine) {
        return None;
    }
    let own = &menus[at].busy;
    free_keys(family)
        .iter()
        .find(|k| !taken(k) && !own.iter().any(|b| b.eq_ignore_ascii_case(k)))
        .map(|k| (at, (*k).to_owned()))
}

#[derive(Serialize, Deserialize, Default)]
struct Moves {
    ports: BTreeMap<String, (String, String)>,
    #[serde(default)]
    reload: BTreeMap<String, (String, String)>,
}

fn moves_path() -> PathBuf {
    if cfg!(test) {
        return std::env::temp_dir().join(format!("dvr-menu-keys-{}.json", std::process::id()));
    }
    crate::launcher::workspace()
        .join("cache")
        .join("menu-keys.json")
}

fn read_moves() -> Moves {
    read_small(&moves_path())
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

pub(crate) fn lines_of(menus: &[Menu], moved: Option<&(String, String)>) -> Vec<MenuKey> {
    menus
        .iter()
        .enumerate()
        .map(|(i, m)| MenuKey {
            name: m.name,
            key: m.key.clone(),
            moved_from: moved
                .filter(|(_, to)| m.settings.is_some() && to.eq_ignore_ascii_case(&m.key))
                .map(|(from, _)| from.clone()),
            clash: menus
                .iter()
                .enumerate()
                .find(|(j, o)| *j != i && o.key.eq_ignore_ascii_case(&m.key))
                .map(|(_, o)| o.name),
            role: "open",
        })
        .collect()
}

fn vk_name(code: u32) -> String {
    match code {
        0x2D => "INSERT".to_owned(),
        0x2E => "DELETE".to_owned(),
        0x24 => "HOME".to_owned(),
        0x23 => "END".to_owned(),
        0x21 => "PRIOR".to_owned(),
        0x22 => "NEXT".to_owned(),
        0x91 => "SCROLL".to_owned(),
        0x13 => "PAUSE".to_owned(),
        0x70..=0x87 => format!("F{}", code - 0x6F),
        _ => format!("0x{code:02X}"),
    }
}

pub(crate) fn hook_key(value: &str) -> Option<String> {
    let v = value.trim();
    if v.is_empty() {
        return None;
    }
    let lower = v.to_ascii_lowercase();
    if lower == "none" || lower == "0" {
        return Some("NONE".to_owned());
    }
    if let Some(hex) = lower.strip_prefix("0x") {
        return u32::from_str_radix(hex, 16).ok().map(vk_name);
    }
    let compact: String = v
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect::<String>()
        .to_ascii_uppercase();
    match compact.as_str() {
        "SCROLLLOCK" | "SCROLL" => return Some("SCROLL".to_owned()),
        "PAUSE" | "BREAK" => return Some("PAUSE".to_owned()),
        "INS" => return Some("INSERT".to_owned()),
        "`" | "~" => return Some("`".to_owned()),
        _ => {}
    }
    let numpad = compact
        .strip_prefix("NUM")
        .filter(|rest| !rest.starts_with("PAD") && rest.len() == 1)
        .map(|rest| format!("NUMPAD{rest}"));
    key_name(numpad.as_deref().unwrap_or(&compact)).or(Some(compact))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Reload {
    pub ini: PathBuf,
    pub key: String,
    pub set: Option<String>,
}

pub(crate) fn vicehook_reload(port: &Port) -> Option<Reload> {
    let mods = port.dir(Dest::Mods)?;
    if !mods.join("ViceHook.dll").is_file() {
        return None;
    }
    let ini = mods.join("ViceHook.ini");
    let set = read_small(&ini)
        .and_then(|text| read_ini(&text, "keys", "reload_key"))
        .filter(|v| !v.trim().is_empty());
    let key = set
        .as_deref()
        .and_then(hook_key)
        .unwrap_or_else(|| "INSERT".to_owned());
    Some(Reload { ini, key, set })
}

fn reload_is_automatic(reload: &Reload, moved: Option<&(String, String)>) -> bool {
    match &reload.set {
        None => true,
        Some(raw) => moved.is_some_and(|(_, to)| to.eq_ignore_ascii_case(raw.trim())),
    }
}

pub(crate) fn new_reload_key(
    menus: &[Menu],
    reload: &Reload,
    moved: Option<&(String, String)>,
) -> Option<(&'static str, &'static str)> {
    if !menus.iter().any(|m| m.name == VISE_MENU) || !reload_is_automatic(reload, moved) {
        return None;
    }
    let taken = |k: &str| {
        menus.iter().any(|m| {
            m.key.eq_ignore_ascii_case(k) || m.busy.iter().any(|b| b.eq_ignore_ascii_case(k))
        })
    };
    if !menus
        .iter()
        .any(|m| m.key.eq_ignore_ascii_case(&reload.key))
    {
        return None;
    }
    RELOAD_FREE.iter().copied().find(|(name, _)| !taken(name))
}

fn reload_line(menus: &[Menu], reload: &Reload, moved: Option<&(String, String)>) -> MenuKey {
    MenuKey {
        name: VICEHOOK,
        key: reload.key.clone(),
        moved_from: moved
            .filter(|(_, to)| {
                reload
                    .set
                    .as_deref()
                    .is_some_and(|raw| raw.trim().eq_ignore_ascii_case(to))
            })
            .map(|(from, _)| from.clone()),
        clash: menus
            .iter()
            .find(|m| m.key.eq_ignore_ascii_case(&reload.key))
            .map(|m| m.name),
        role: "reload",
    }
}

pub(crate) fn lines(port: &Port) -> Vec<MenuKey> {
    let menus = menus_on(port);
    let reload = vicehook_reload(port);
    if menus.is_empty() && reload.is_none() {
        return Vec::new();
    }
    let moves = read_moves();
    let mut out = lines_of(&menus, moves.ports.get(&port.key()));
    if let Some(reload) = reload {
        for line in out.iter_mut().filter(|l| l.clash.is_none()) {
            if line.key.eq_ignore_ascii_case(&reload.key) {
                line.clash = Some(VICEHOOK);
            }
        }
        out.push(reload_line(&menus, &reload, moves.reload.get(&port.key())));
    }
    out
}

fn write_moves(moves: &Moves) {
    if let Ok(text) = serde_json::to_string(moves) {
        let path = moves_path();
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(path, text);
    }
}

pub(crate) fn settle_reload(port: &Port) -> Option<String> {
    let menus = menus_on(port);
    let reload = vicehook_reload(port)?;
    let mut moves = read_moves();
    let (name, value) = new_reload_key(&menus, &reload, moves.reload.get(&port.key()))?;
    let old = read_small(&reload.ini).unwrap_or_default();
    let text = write_ini(&old, "keys", "reload_key", value);
    let temp = reload.ini.with_extension("ini.dvr-tmp");
    if std::fs::write(&temp, text).is_err() || std::fs::rename(&temp, &reload.ini).is_err() {
        let _ = std::fs::remove_file(&temp);
        return None;
    }
    moves
        .reload
        .insert(port.key(), (reload.key.clone(), value.to_owned()));
    write_moves(&moves);
    Some(format!(
        "ViceHook reloaded every plugin with {}, the key that opens VISE's menu, so DVR moved ViceHook's reload key to {} in ViceHook.ini.",
        reload.key,
        if name == "PAUSE" { "Pause" } else { name }
    ))
}

pub(crate) fn settle(port: &Port) {
    settle_reload(port);
    let menus = menus_on(port);
    let Some((at, key)) = new_key(&menus, port.family) else {
        return;
    };
    let Some(ini) = menus[at].settings.clone() else {
        return;
    };
    let old = read_small(&ini).unwrap_or_default();
    let text = write_ini(&old, "keys", "open", &key);
    let temp = ini.with_extension("ini.dvr-tmp");
    if std::fs::write(&temp, text).is_err() || std::fs::rename(&temp, &ini).is_err() {
        let _ = std::fs::remove_file(&temp);
        return;
    }
    let mut moves = read_moves();
    moves.ports.insert(port.key(), (menus[at].key.clone(), key));
    write_moves(&moves);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn menu(name: &'static str, key: &str, editable: bool) -> Menu {
        Menu {
            name,
            key: key.to_owned(),
            settings: editable.then(|| PathBuf::from("ViceMenu.ini")),
            busy: if editable {
                vicemenu_busy("")
            } else {
                Vec::new()
            },
        }
    }

    #[test]
    fn a_second_menu_on_the_same_key_moves_vicemenu_to_a_free_key() {
        let menus = [
            menu(VICEMENU, "F4", true),
            menu(KEROSENE, "F4", false),
            menu(VISE_MENU, "Insert", false),
        ];
        assert_eq!(new_key(&menus, Family::Vodka), Some((0, "NEXT".to_owned())));
        assert_eq!(
            new_key(&menus, Family::Victory),
            Some((0, "NEXT".to_owned()))
        );
        let taken = [
            menu(KEROSENE, "NEXT", false),
            menu(VICEMENU, "F4", true),
            menu(VISE_MENU, "F4", false),
        ];
        assert_eq!(new_key(&taken, Family::Larp), Some((1, "PRIOR".to_owned())));
        let mut hotkeys = menu(VICEMENU, "F4", true);
        hotkeys.busy = vicemenu_busy("[keys]\nopen=F4\nup2=NEXT\n[hotkeys]\nPRIOR=God mode\n");
        let crowded = [hotkeys, menu(KEROSENE, "F4", false)];
        assert_eq!(
            new_key(&crowded, Family::Vodka),
            Some((0, "F13".to_owned()))
        );
        let apart = [menu(VICEMENU, "F4", true), menu(KEROSENE, "F7", false)];
        assert_eq!(new_key(&apart, Family::Victory), None);
        let unknown = [menu(KEROSENE, "F4", false), menu(VISE_MENU, "F4", false)];
        assert_eq!(new_key(&unknown, Family::Vodka), None);
        let shown = lines_of(&unknown, None);
        assert_eq!(shown[0].clash, Some(VISE_MENU));
        let moved = [menu(VICEMENU, "NEXT", true), menu(KEROSENE, "F4", false)];
        let shown = lines_of(&moved, Some(&("F4".to_owned(), "NEXT".to_owned())));
        assert_eq!(shown[0].moved_from.as_deref(), Some("F4"));
        assert_eq!(shown[0].clash, None);
        assert_eq!(shown[1].moved_from, None);
    }

    #[test]
    fn the_open_key_is_written_into_vicemenus_own_file_and_nothing_else_changes() {
        let file =
            "[menu]\r\ngod=1\r\n[keys]\r\nopen=F4\r\nup=NUMPAD8\r\n[hotkeys]\r\nPRIOR=God mode\r\n";
        assert_eq!(read_ini(file, "keys", "open").as_deref(), Some("F4"));
        let written = write_ini(file, "keys", "open", "F3");
        assert_eq!(
            written,
            "[menu]\r\ngod=1\r\n[keys]\r\nopen=F3\r\nup=NUMPAD8\r\n[hotkeys]\r\nPRIOR=God mode\r\n"
        );
        let without = "[menu]\ngod=1\n\n[hotkeys]\nPRIOR=God mode\n";
        assert_eq!(
            write_ini(without, "keys", "open", "F3"),
            "[menu]\ngod=1\n\n[hotkeys]\nPRIOR=God mode\n\n[keys]\nopen=F3\n"
        );
        let other_keys = "[keys]\nup=NUMPAD8\n\n[hotkeys]\nF13=Go to Home\n";
        assert_eq!(
            write_ini(other_keys, "keys", "open", "F2"),
            "[keys]\nup=NUMPAD8\nopen=F2\n\n[hotkeys]\nF13=Go to Home\n"
        );
        assert_eq!(write_ini("", "keys", "open", "F3"), "[keys]\nopen=F3\n");
        assert_eq!(
            read_ini("menu_key=F9\n", "", "menu_key").as_deref(),
            Some("F9")
        );
        assert_eq!(key_name("f4").as_deref(), Some("F4"));
        assert_eq!(key_name("auto"), None);
        assert_eq!(key_name("F25"), None);
        assert_eq!(key_name("NUMPAD5").as_deref(), Some("NUMPAD5"));
        assert_eq!(key_name("PageDown").as_deref(), Some("NEXT"));
    }

    #[test]
    fn vicehooks_reload_key_leaves_insert_to_vises_menu_unless_the_player_chose_it() {
        assert_eq!(hook_key("Insert").as_deref(), Some("INSERT"));
        assert_eq!(hook_key("0x2D").as_deref(), Some("INSERT"));
        assert_eq!(hook_key("0x91").as_deref(), Some("SCROLL"));
        assert_eq!(hook_key("Page Up").as_deref(), Some("PRIOR"));
        assert_eq!(hook_key("Num 5").as_deref(), Some("NUMPAD5"));
        assert_eq!(hook_key("F12").as_deref(), Some("F12"));
        assert_eq!(hook_key("none").as_deref(), Some("NONE"));
        assert_eq!(hook_key("0").as_deref(), Some("NONE"));
        assert_eq!(hook_key("`").as_deref(), Some("`"));
        assert_eq!(hook_key(" "), None);
        let menus = [
            menu(VICEMENU, "NEXT", true),
            menu(KEROSENE, "F4", false),
            menu(VISE_MENU, "Insert", false),
        ];
        let default = Reload {
            ini: PathBuf::from("ViceHook.ini"),
            key: "INSERT".into(),
            set: None,
        };
        assert_eq!(
            new_reload_key(&menus, &default, None),
            Some(("PAUSE", "0x13"))
        );
        let by_hand = Reload {
            set: Some("Insert".into()),
            ..default.clone()
        };
        assert_eq!(
            new_reload_key(&menus, &by_hand, None),
            None,
            "the player's own key stays"
        );
        let line = reload_line(&menus, &by_hand, None);
        assert_eq!((line.clash, line.role), (Some(VISE_MENU), "reload"));
        let moved = ("INSERT".to_owned(), "0x13".to_owned());
        let dvrs = Reload {
            key: "PAUSE".into(),
            set: Some("0x13".into()),
            ..default.clone()
        };
        assert_eq!(
            new_reload_key(&menus, &dvrs, Some(&moved)),
            None,
            "no clash left"
        );
        let line = reload_line(&menus, &dvrs, Some(&moved));
        assert_eq!(line.moved_from.as_deref(), Some("INSERT"));
        assert_eq!(line.clash, None);
        let own_later = Reload {
            key: "F9".into(),
            set: Some("F9".into()),
            ..default.clone()
        };
        assert_eq!(
            reload_line(&menus, &own_later, Some(&moved)).moved_from,
            None
        );
        let without_vise = [menu(VICEMENU, "Insert", true)];
        assert_eq!(new_reload_key(&without_vise, &default, None), None);
        let mut pause_busy = menu(VICEMENU, "NEXT", true);
        pause_busy.busy.push("PAUSE".into());
        let crowded = [pause_busy, menu(VISE_MENU, "Insert", false)];
        assert_eq!(
            new_reload_key(&crowded, &default, None),
            Some(("F13", "0x7C"))
        );
        assert_eq!(
            write_ini("[keys]\nconsole_key=`\n", "keys", "reload_key", "0x13"),
            "[keys]\nconsole_key=`\nreload_key=0x13\n"
        );
    }

    #[test]
    fn vicehook_is_listed_beside_the_menus_and_its_file_is_read_where_it_loads() {
        let root = std::env::temp_dir().join(format!("dvr-menu-hook-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let exe_dir = root.join("Vodka");
        let mods = exe_dir.join("mods");
        std::fs::create_dir_all(exe_dir.join("plugins")).unwrap();
        std::fs::create_dir_all(&mods).unwrap();
        std::fs::write(exe_dir.join("vodka.exe"), b"MZ").unwrap();
        std::fs::write(exe_dir.join("plugins").join("vise-menu.asi"), b"MZ").unwrap();
        std::fs::write(mods.join("ViceHook.dll"), b"MZ").unwrap();
        let Some(port) = Port::from_program(exe_dir.join("vodka.exe")) else {
            let _ = std::fs::remove_dir_all(&root);
            return;
        };
        let port = Port {
            mods: Some(mods.clone()),
            ..port
        };
        let reload = vicehook_reload(&port).unwrap();
        assert_eq!(
            (reload.key.as_str(), reload.set.as_deref()),
            ("INSERT", None)
        );
        let shown = lines(&port);
        assert_eq!(shown.len(), 2);
        assert_eq!(shown[0].name, VISE_MENU);
        assert_eq!(shown[0].clash, Some(VICEHOOK));
        assert_eq!(shown[1].role, "reload");
        assert_eq!(shown[1].clash, Some(VISE_MENU));
        assert!(settle_reload(&port).is_some());
        let text = std::fs::read_to_string(mods.join("ViceHook.ini")).unwrap();
        assert_eq!(text, "[keys]\nreload_key=0x13\n");
        let shown = lines(&port);
        assert_eq!(shown[1].key, "PAUSE");
        assert_eq!(shown[1].moved_from.as_deref(), Some("INSERT"));
        assert_eq!((shown[0].clash, shown[1].clash), (None, None));
        assert!(settle_reload(&port).is_none());
        std::fs::write(mods.join("ViceHook.ini"), "[keys]\nreload_key=Insert\n").unwrap();
        assert!(settle_reload(&port).is_none(), "a key set by hand stays");
        assert_eq!(lines(&port)[1].clash, Some(VISE_MENU));
        let _ = std::fs::remove_file(moves_path());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn menus_are_found_where_the_port_loads_them_and_vicemenu_is_moved_on_disk() {
        let root = std::env::temp_dir().join(format!("dvr-menu-keys-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let exe_dir = root.join("Vodka");
        let mods = exe_dir.join("mods");
        std::fs::create_dir_all(mods.join("Kerosene")).unwrap();
        std::fs::write(exe_dir.join("vodka.exe"), b"MZ").unwrap();
        std::fs::write(mods.join("ViceMenu.asi"), b"MZ").unwrap();
        std::fs::write(mods.join("ViceMenu.ini"), "[keys]\nopen=F4\n").unwrap();
        let Some(port) = Port::from_program(exe_dir.join("vodka.exe")) else {
            let _ = std::fs::remove_dir_all(&root);
            return;
        };
        let port = Port {
            mods: Some(mods.clone()),
            ..port
        };
        let found = menus_on(&port);
        let names: Vec<(&str, &str)> = found.iter().map(|m| (m.name, m.key.as_str())).collect();
        assert_eq!(names, [(VICEMENU, "F4"), (KEROSENE, "F4")]);
        let menus = found.clone();
        let (at, key) = new_key(&menus, port.family).unwrap();
        let ini = menus[at].settings.clone().unwrap();
        let text = write_ini(
            &std::fs::read_to_string(&ini).unwrap(),
            "keys",
            "open",
            &key,
        );
        std::fs::write(&ini, text).unwrap();
        let after = menus_on(&port);
        assert_eq!(after[0].key, "NEXT");
        assert_eq!(new_key(&after, port.family), None);
        let _ = std::fs::remove_dir_all(&root);
    }
}
