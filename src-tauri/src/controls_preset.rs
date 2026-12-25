use serde::Serialize;
use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, PoisonError};
use std::time::SystemTime;

pub(crate) const MIN_SENSITIVITY: f64 = 0.05;
pub(crate) const MAX_SENSITIVITY: f64 = 10.0;
const KEEP_BACKUPS: usize = 5;
const BACKUP_MARK: &str = ".bak-";

const NAMES: &[&str] = &[
    "LARP_CONTROLS_INI",
    "LARP_MNK_BINDINGS",
    "AutoPadLayout",
    "DARNER_CONTROLS_INI",
    "VICTORY_NATIVE_KEYS",
    "VICTORY_KBM_GTA",
    "VICTORY_MNK_BINDINGS",
    "VICTORY_MOUSE_CAMERA",
    "VICTORY_MOUSE_SENS",
    "LARP_CONTROLS",
    "LARP_PROMPTS",
    "LARP_MOUSE_CAMERA",
    "LARP_KEYBOARD_DRIVING",
    "LARP_VEHICLE_AUTO_CENTER",
    "LARP_DS_TRIGGERS",
    "LEONIDA_CONTROLS_INI",
    "LEONIDA_CONTROLS",
    "LEONIDA_PROMPTS",
    "LEONIDA_MOUSE_CAMERA",
    "LEONIDA_KEYBOARD_DRIVING",
    "LEONIDA_VEHICLE_AUTO_CENTER",
    "LEONIDA_DS_TRIGGERS",
];

pub(crate) const NATIVE_SENSITIVITY: &str = "VICTORY_MOUSE_SENS";

const LARP: &str = "\
profile = custom
pad_layout = classic
sensitivity = 1.0
invert_y = 0
wheel_invert = 0
ads_sensitivity = 1.0
vehicle_auto_center = auto
keyboard_driving = 1
smooth_steering = 1
wheel_phone_back = 1
lmb_melee = 0
flight_mouse = 0
move_up = W
move_down = S
move_left = A
move_right = D
sprint = SHIFT
confirm = ENTER
jump = SPACE
melee = none
reload = R
cancel = BACKSPACE
enter_vehicle = F
interact = E
weapon_wheel = TAB
cover = Q
crouch = CTRL
look_behind = C
focus = CAPSLOCK
view = V, M
menu = ESC
pause = P
map = none
dpad_up = UP, T
dpad_down = DOWN
dpad_left = LEFT, G
dpad_right = RIGHT
aim_key = Z
shoot_key = X
right_stick_mouse = ALT
right_stick_up = I
right_stick_down = K
right_stick_left = J
right_stick_right = L
walk = none
handbrake = SPACE
horn = E
radio_wheel = Q
headlights = H
left_stick_drag = MOUSE4
right_stick_drag = MOUSE5
flight_throttle_up = W, NUMADD
flight_throttle_down = S, NUMSUBTRACT
flight_yaw_left = A, NUM7
flight_yaw_right = D, NUM9
flight_pitch_down = NUM8, I
flight_pitch_up = NUM5, K
flight_roll_left = NUM4, J
flight_roll_right = NUM6, L
flight_fire = SPACE, NUM0
flight_gear = G
";

const MANDY: &str = "\
profile = custom
sensitivity = 1.0
invert_y = 0
wheel_invert = 0
ads_sensitivity = 1.0
vehicle_auto_center = auto
keyboard_driving = 1
gas_rise_ms = 0
gas_fall_ms = 250
lmb_melee = 0
flight_mouse = 0
move_up = W
move_down = S
move_left = A
move_right = D
sprint = SHIFT
confirm = ENTER
jump = SPACE
melee = none
reload = R
cancel = BACKSPACE
enter_vehicle = F
interact = E
weapon_wheel = TAB
cover = Q
crouch = CTRL
look_behind = C
focus = CAPSLOCK
view = V, M
menu = ESC
pause = P
map = none
dpad_up = UP, T
dpad_down = DOWN
dpad_left = LEFT, G
dpad_right = RIGHT
aim_key = Z
shoot_key = X
right_stick_mouse = ALT
walk = none
handbrake = SPACE
horn = E
radio_wheel = Q
headlights = H
left_stick_drag = MOUSE4
right_stick_drag = MOUSE5
flight_throttle_up = W, NUMADD
flight_throttle_down = S, NUMSUBTRACT
flight_yaw_left = A, NUM7
flight_yaw_right = D, NUM9
flight_pitch_down = NUM8, I
flight_pitch_up = NUM5, K
flight_roll_left = NUM4, J
flight_roll_right = NUM6, L
flight_fire = SPACE, NUM0
flight_gear = G
online_chat = Y
online_accept = U
first_person_key = F7
trainer_key = F4
menu_key = F1
panel_key = F3
";

const DARNER: &str = "\
profile = custom
enabled = 1
sensitivity = 1.0
invert_y = 0
wheel_invert = 0
ads_sensitivity = 1.0
vehicle_auto_center = auto
keyboard_driving = 1
lmb_melee = 0
flight_mouse = 0
move_up = W
move_down = S
move_left = A
move_right = D
sprint = SHIFT
confirm = ENTER
jump = SPACE
melee = none
reload = R
cancel = BACKSPACE
enter_vehicle = F
interact = E
weapon_wheel = TAB
cover = Q
crouch = CTRL
look_behind = C
focus = CAPSLOCK
view = V, M
menu = ESC
pause = P
map = none
dpad_up = UP, T
dpad_down = DOWN
dpad_left = LEFT, G
dpad_right = RIGHT
aim_key = Z
shoot_key = X
right_stick_mouse = ALT
right_stick_up = I
right_stick_down = K
right_stick_left = J
right_stick_right = L
walk = none
handbrake = SPACE
horn = E
radio_wheel = Q
headlights = H
left_stick_drag = MOUSE4
right_stick_drag = MOUSE5
flight_throttle_up = W, NUMADD
flight_throttle_down = S, NUMSUBTRACT
flight_yaw_left = A, NUM7
flight_yaw_right = D, NUM9
flight_pitch_down = NUM8, I
flight_pitch_up = NUM5, K
flight_roll_left = NUM4, J
flight_roll_right = NUM6, L
flight_fire = SPACE, NUM0
flight_gear = G
";

const VODKA: &str = "\
Enabled = 1
NativeAim = 1
AimSensitivity = 0.0015
Sensitivity = 0.135
InvertY = 0
MenuMouse = 1
Prompts = keys
AutoPadLayout = 0
KeyboardDriving = 1
VehicleAutoCenter = auto
NativeActions = 1
WheelWeaponSwitch = 1
Headlights = H
QuickThrow = G
SwitchShoulder = X
Dive = Ctrl
VehicleAim = Mouse2
Horn = E
Handbrake = Space
AircraftYawLeft = Q
AircraftYawRight = E
AircraftPitchForward = Num8, Shift
AircraftPitchBack = Num5, Ctrl
AircraftGear = G
Focus = CapsLock, Mouse4
RightStickMouse = Alt
MoveUp = W
MoveDown = S
MoveLeft = A, Num4
MoveRight = D, Num6
Sprint = none
SprintMode = tap
RT = Mouse1
LT = Mouse2
A = Shift, Enter
B = R, Backspace
X = Space
Y = F
LB = Tab
RB = Q, Mouse5
LS = Ctrl
RS = C, Mouse3
Menu = Esc, P
View = V
DpadUp = Up
DpadDown = Down
DpadLeft = Left
DpadRight = E, Right
LookUp = I
LookDown = K
LookLeft = J
LookRight = L
";

const TEQUILA: &str = "\
Enabled = 1
NativeAim = 1
AimSensitivity = 0.0015
Sensitivity = 0.135
InvertY = 0
MenuMouse = 1
KeyboardDriving = 1
VehicleAutoCenter = auto
NativeActions = 1
WheelWeaponSwitch = 1
Headlights = H
QuickThrow = G
SwitchShoulder = X
Dive = Ctrl
VehicleAim = Mouse2
Handbrake = Space
AircraftYawLeft = Q
AircraftYawRight = E
Focus = CapsLock, Mouse4
RightStickMouse = Alt
MoveUp = W
MoveDown = S
MoveLeft = A
MoveRight = D
Sprint = none
SprintMode = tap
RT = Mouse1
LT = Mouse2
A = Shift, Enter
B = R, Backspace
X = Space
Y = F
LB = Tab
RB = Q, Mouse5
LS = Ctrl
RS = C, Mouse3
Menu = Esc, P
View = V
DpadUp = Up
DpadDown = Down
DpadLeft = Left
DpadRight = E, Right
LookUp = I
LookDown = K
LookLeft = J
LookRight = L
";

const VICTORY: &str = "\
Sensitivity = 0.045
MoveUp = W
MoveDown = S
MoveLeft = A
MoveRight = D
RT = Mouse1
LT = Mouse2
A = Shift, Enter
X = Space
B = R, Backspace
Y = F
LB = Tab
RB = Q
LS = Ctrl
RS = C, Mouse3
View = V
Menu = Esc, P
DpadUp = Up
DpadDown = Down
DpadLeft = Left, G
DpadRight = Right, E
";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Family {
    Larp,
    Mandy,
    Vodka,
    Tequila,
    Darner,
    Victory,
    VictoryNative,
    Revictory,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Kind {
    File,
    Switches,
    BuiltIn,
    Unknown,
}

struct Scale {
    keys: &'static [&'static str],
    base: f64,
}

impl Family {
    pub(crate) fn kind(self) -> Kind {
        match self {
            Family::Larp
            | Family::Mandy
            | Family::Vodka
            | Family::Tequila
            | Family::Darner
            | Family::Victory => Kind::File,
            Family::Revictory => Kind::Switches,
            Family::VictoryNative => Kind::BuiltIn,
            Family::Unknown => Kind::Unknown,
        }
    }

    pub(crate) fn file_name(self) -> Option<&'static str> {
        match self {
            Family::Larp | Family::Mandy | Family::Darner => Some("controls.ini"),
            Family::Vodka | Family::Tequila | Family::Victory => Some("bindings.ini"),
            _ => None,
        }
    }

    pub(crate) fn path_var(self) -> Option<&'static str> {
        match self {
            Family::Larp => Some("LARP_CONTROLS_INI"),
            Family::Mandy => Some("LEONIDA_CONTROLS_INI"),
            Family::Vodka | Family::Tequila => Some("LARP_MNK_BINDINGS"),
            Family::Darner => Some("DARNER_CONTROLS_INI"),
            Family::Victory => Some("VICTORY_MNK_BINDINGS"),
            _ => None,
        }
    }

    pub(crate) fn template(self) -> Option<&'static str> {
        match self {
            Family::Larp => Some(LARP),
            Family::Mandy => Some(MANDY),
            Family::Darner => Some(DARNER),
            Family::Vodka => Some(VODKA),
            Family::Tequila => Some(TEQUILA),
            Family::Victory => Some(VICTORY),
            _ => None,
        }
    }

    fn scale(self) -> Option<Scale> {
        match self {
            Family::Larp | Family::Mandy | Family::Darner => Some(Scale {
                keys: &["sensitivity", "mouse_sensitivity"],
                base: 1.0,
            }),
            Family::Vodka | Family::Tequila => Some(Scale {
                keys: &["AimSensitivity", "MouseSensitivity"],
                base: 0.0015,
            }),
            Family::Victory => Some(Scale {
                keys: &["Sensitivity"],
                base: 0.045,
            }),
            _ => None,
        }
    }

    fn switches(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Family::Revictory => &[("VICTORY_KBM_GTA", "1"), ("VICTORY_MOUSE_CAMERA", "direct")],
            _ => &[],
        }
    }

    pub(crate) fn live_edits(self) -> bool {
        matches!(self, Family::Vodka | Family::Tequila)
    }
}

fn scan(bytes: &[u8]) -> Vec<&'static str> {
    let mut first = [false; 256];
    for name in NAMES {
        first[usize::from(name.as_bytes()[0])] = true;
    }
    let mut found = vec![false; NAMES.len()];
    for (at, byte) in bytes.iter().enumerate() {
        if !first[usize::from(*byte)] {
            continue;
        }
        let rest = &bytes[at..];
        for (index, name) in NAMES.iter().enumerate() {
            if !found[index] && rest.starts_with(name.as_bytes()) {
                found[index] = true;
            }
        }
    }
    NAMES
        .iter()
        .zip(found)
        .filter(|(_, found)| *found)
        .map(|(name, _)| *name)
        .collect()
}

pub(crate) fn names_in(exe: &Path) -> Option<Vec<&'static str>> {
    type Seen = HashMap<(PathBuf, u64, Option<SystemTime>), Vec<&'static str>>;
    static SEEN: Mutex<Option<Seen>> = Mutex::new(None);
    let meta = std::fs::metadata(exe).ok()?;
    if !meta.is_file() || meta.len() > 512 * 1024 * 1024 {
        return None;
    }
    let key = (exe.to_path_buf(), meta.len(), meta.modified().ok());
    if let Some(found) = SEEN
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get_or_insert_with(HashMap::new)
        .get(&key)
    {
        return Some(found.clone());
    }
    let found = scan(&std::fs::read(exe).ok()?);
    SEEN.lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get_or_insert_with(HashMap::new)
        .insert(key, found.clone());
    Some(found)
}

pub(crate) fn reads(exe: &Path, name: &str) -> bool {
    !NAMES.contains(&name) || names_in(exe).is_none_or(|found| found.contains(&name))
}

pub(crate) fn detect(names: &[&str], program: &str) -> Family {
    let has = |name: &'static str| names.contains(&name);
    if has("LEONIDA_CONTROLS_INI") {
        Family::Mandy
    } else if has("DARNER_CONTROLS_INI")
        && (program.eq_ignore_ascii_case("darner") || !has("LARP_CONTROLS_INI"))
    {
        Family::Darner
    } else if has("LARP_CONTROLS_INI") {
        Family::Larp
    } else if has("LARP_MNK_BINDINGS") {
        if has("AutoPadLayout") {
            Family::Vodka
        } else {
            Family::Tequila
        }
    } else if has("VICTORY_NATIVE_KEYS") {
        Family::VictoryNative
    } else if has("VICTORY_KBM_GTA") {
        Family::Revictory
    } else if has("VICTORY_MNK_BINDINGS") {
        Family::Victory
    } else {
        Family::Unknown
    }
}

fn program_of(exe: &Path) -> &str {
    exe.file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or_default()
}

pub(crate) fn family_of(exe: &Path) -> Family {
    names_in(exe).map_or(Family::Unknown, |names| detect(&names, program_of(exe)))
}

fn split_end(line: &str) -> (&str, &str) {
    let body = line.trim_end_matches(['\r', '\n']);
    (body, &line[body.len()..])
}

fn entry(line: &str) -> Option<(&str, &str)> {
    let text = line.trim_start_matches('\u{FEFF}').trim();
    if text.is_empty() || text.starts_with([';', '#', '[']) {
        return None;
    }
    let (key, value) = text.split_once('=')?;
    let value = value.split([';', '#']).next().unwrap_or_default();
    Some((key.trim(), value.trim()))
}

fn inline_comment(line: &str) -> Option<&str> {
    let (_, value) = line.split_once('=')?;
    let at = value.find([';', '#'])?;
    Some(value[at..].trim_end())
}

fn named(key: &str, keys: &[&str]) -> bool {
    keys.iter().any(|name| name.eq_ignore_ascii_case(key))
}

pub(crate) fn value_of(text: &str, keys: &[&str]) -> Option<String> {
    text.lines().rev().find_map(|line| {
        let (key, value) = entry(line)?;
        named(key, keys).then(|| value.to_owned())
    })
}

pub(crate) fn with_value(text: &str, keys: &[&str], value: &str) -> String {
    let mut lines: Vec<String> = text.split_inclusive('\n').map(str::to_owned).collect();
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let found = lines
        .iter()
        .rposition(|line| entry(split_end(line).0).is_some_and(|(key, _)| named(key, keys)));
    if let Some(index) = found {
        let (body, end) = split_end(&lines[index]);
        let bom = if body.starts_with('\u{FEFF}') {
            "\u{FEFF}"
        } else {
            ""
        };
        let key = entry(body).map_or(keys[0], |(key, _)| key);
        let line = match inline_comment(body) {
            Some(comment) => format!("{bom}{key} = {value} {comment}{end}"),
            None => format!("{bom}{key} = {value}{end}"),
        };
        lines[index] = line;
        return lines.concat();
    }
    if let Some(last) = lines.last_mut() {
        if !last.ends_with('\n') {
            last.push_str(newline);
        }
    }
    lines.push(format!("{} = {value}{newline}", keys[0]));
    lines.concat()
}

fn plain(value: f64) -> String {
    let text = format!("{value:.6}");
    let text = text.trim_end_matches('0');
    text.strip_suffix('.').unwrap_or(text).to_owned()
}

pub(crate) fn plain_sensitivity(multiplier: f64) -> String {
    plain(multiplier)
}

pub(crate) fn valid_sensitivity(multiplier: f64) -> bool {
    multiplier.is_finite() && (MIN_SENSITIVITY..=MAX_SENSITIVITY).contains(&multiplier)
}

fn positive(value: &str) -> Option<f64> {
    value
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|value| value.is_finite() && *value > 0.0)
}

pub(crate) fn sensitivity(text: &str, family: Family) -> Option<f64> {
    let wanted = family.scale()?;
    let value = match value_of(text, wanted.keys) {
        None => wanted.base,
        Some(value) => positive(&value)?,
    };
    Some((value / wanted.base * 1000.0).round() / 1000.0)
}

pub(crate) fn with_sensitivity(text: &str, family: Family, multiplier: f64) -> Option<String> {
    let wanted = family.scale()?;
    Some(with_value(
        text,
        wanted.keys,
        &plain(wanted.base * multiplier),
    ))
}

pub(crate) fn path_in(dir: &Path, family: Family) -> Option<PathBuf> {
    family.file_name().map(|name| dir.join(name))
}

fn unsupported() -> io::Error {
    io::Error::new(io::ErrorKind::Unsupported, "no key file for this port")
}

fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut part = path.as_os_str().to_owned();
    part.push(".part");
    let part = PathBuf::from(part);
    std::fs::write(&part, bytes)?;
    std::fs::rename(&part, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&part);
    })
}

pub(crate) fn ensure(dir: &Path, family: Family) -> io::Result<PathBuf> {
    let (Some(path), Some(template)) = (path_in(dir, family), family.template()) else {
        return Err(unsupported());
    };
    if !path.is_file() {
        write(&path, template.as_bytes())?;
    }
    Ok(path)
}

fn backup_prefix(path: &Path) -> Option<String> {
    Some(format!("{}{BACKUP_MARK}", path.file_name()?.to_str()?))
}

pub(crate) fn backups(path: &Path) -> Vec<PathBuf> {
    let (Some(prefix), Some(dir)) = (backup_prefix(path), path.parent()) else {
        return Vec::new();
    };
    let mut found: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|found| {
            found.is_file()
                && found
                    .file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| name.starts_with(&prefix) && !name.ends_with(".part"))
        })
        .collect();
    found.sort();
    found
}

pub(crate) fn backup(path: &Path) -> io::Result<Option<PathBuf>> {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    if let Some(same) = backups(path)
        .into_iter()
        .find(|kept| std::fs::read(kept).is_ok_and(|kept| kept == bytes))
    {
        return Ok(Some(same));
    }
    let Some(prefix) = backup_prefix(path) else {
        return Ok(None);
    };
    let stamp = crate::patches::stamp(SystemTime::now());
    let mut to = path.with_file_name(format!("{prefix}{stamp}"));
    let mut again = 1;
    while to.exists() {
        to = path.with_file_name(format!("{prefix}{stamp}-{again}"));
        again += 1;
    }
    write(&to, &bytes)?;
    let mut kept = backups(path);
    while kept.len() > KEEP_BACKUPS {
        let oldest = kept.remove(0);
        let _ = std::fs::remove_file(oldest);
    }
    Ok(Some(to))
}

pub(crate) fn restorable(path: &Path) -> Option<PathBuf> {
    let current = std::fs::read(path).ok();
    backups(path)
        .into_iter()
        .rev()
        .find(|kept| std::fs::read(kept).ok() != current)
}

pub(crate) fn restore(path: &Path) -> io::Result<Option<PathBuf>> {
    let Some(from) = restorable(path) else {
        return Ok(None);
    };
    let bytes = std::fs::read(&from)?;
    backup(path)?;
    write(path, &bytes)?;
    Ok(Some(from))
}

pub(crate) fn reset(dir: &Path, family: Family) -> io::Result<PathBuf> {
    let (Some(path), Some(template)) = (path_in(dir, family), family.template()) else {
        return Err(unsupported());
    };
    let old = std::fs::read_to_string(&path).ok();
    let kept = family.scale().and_then(|wanted| {
        let raw = value_of(old.as_deref()?, wanted.keys)?;
        positive(&raw).map(|_| (wanted.keys, raw))
    });
    let fresh = match kept {
        Some((keys, raw)) => with_value(template, keys, &raw),
        None => template.to_owned(),
    };
    if old.as_deref() == Some(fresh.as_str()) {
        return Ok(path);
    }
    backup(&path)?;
    write(&path, fresh.as_bytes())?;
    Ok(path)
}

pub(crate) fn set_sensitivity(path: &Path, family: Family, multiplier: f64) -> io::Result<()> {
    let text = std::fs::read_to_string(path)?;
    let changed = with_sensitivity(&text, family, multiplier).ok_or_else(unsupported)?;
    if changed != text {
        write(path, changed.as_bytes())?;
    }
    Ok(())
}

pub(crate) fn own_files(
    family: Family,
    exe: &Path,
    data: Option<&Path>,
    home: Option<&Path>,
) -> Vec<PathBuf> {
    let (Some(name), Some(dir)) = (family.file_name(), exe.parent()) else {
        return Vec::new();
    };
    let root = dir
        .file_name()
        .is_some_and(|folder| folder.eq_ignore_ascii_case("bin"))
        .then(|| dir.parent())
        .flatten();
    let mut places = Vec::new();
    match family {
        Family::Larp | Family::Mandy | Family::Darner => {
            for base in root.into_iter().chain([dir]) {
                places.push(base.join(name));
                places.push(base.join("data").join("7952987A").join(name));
            }
            if family != Family::Darner {
                places.extend(data.map(|data| data.join(name)));
            }
        }
        Family::Vodka | Family::Tequila => {
            places.extend(root.map(|root| root.join(name)));
            places.push(dir.join(name));
            places.extend(data.map(|data| data.join("larp").join(name)));
        }
        Family::Victory => places.extend(home.map(|home| home.join(name))),
        _ => {}
    }
    let mut found: Vec<PathBuf> = Vec::new();
    for place in places {
        if place.is_file() && !found.contains(&place) {
            found.push(place);
        }
    }
    found
}

pub(crate) fn taken(family: Family, switches: &str) -> Option<&'static str> {
    let var = family.path_var().filter(|_| family != Family::Darner)?;
    let value = switches
        .lines()
        .rev()
        .filter_map(|line| line.trim().split_once('='))
        .find(|(name, _)| name.trim() == var)
        .map(|(_, value)| value.trim())?;
    (!value.is_empty() && crate::launch_profile::safe_switch(var, value)).then_some(var)
}

#[derive(Debug, PartialEq)]
pub(crate) enum Applied {
    File { var: &'static str, path: PathBuf },
    Switches(Vec<&'static str>),
    Kept(&'static str),
    BuiltIn,
    Unknown,
}

impl Applied {
    pub(crate) fn line(&self) -> String {
        match self {
            Applied::File { var, path } => format!(
                "GTA V style keys: the port reads DVR's key file {} ({var}). Your own key files are not changed.",
                path.display()
            ),
            Applied::Switches(names) if names.is_empty() => {
                "GTA V style keys: your switches already choose the port's own keyboard and mouse."
                    .to_owned()
            }
            Applied::Switches(names) => format!(
                "GTA V style keys: {} turn on the port's own GTA V keys and its 1:1 mouse camera.",
                names.join(", ")
            ),
            Applied::Kept(var) => format!(
                "GTA V style keys are on, but {var} is already set (by your switches, or for a key file found in another launcher), so that file is used."
            ),
            Applied::BuiltIn => "This port already uses GTA V's PC keys.".to_owned(),
            Applied::Unknown => {
                "GTA V style keys: DVR does not know this port's key file, so the port keeps its own keys."
                    .to_owned()
            }
        }
    }
}

fn already(command: &Command, name: &str) -> bool {
    command
        .get_envs()
        .any(|(key, value)| key == name && value.is_some_and(|value| !value.is_empty()))
}

pub(crate) fn apply(dir: &Path, exe: &Path, command: &mut Command) -> io::Result<Applied> {
    let names = names_in(exe).unwrap_or_default();
    let family = detect(&names, program_of(exe));
    if let Some(var) = family.path_var() {
        if already(command, var) {
            return Ok(Applied::Kept(var));
        }
        let path = ensure(dir, family)?;
        if !crate::launch_profile::safe_switch(var, &path.to_string_lossy()) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                path.display().to_string(),
            ));
        }
        command.env(var, &path);
        return Ok(Applied::File { var, path });
    }
    Ok(match family.kind() {
        Kind::Switches => {
            let wanted: Vec<(&'static str, &'static str)> = family
                .switches()
                .iter()
                .copied()
                .filter(|(name, _)| names.contains(name) && !already(command, name))
                .collect();
            for (name, value) in &wanted {
                command.env(name, value);
            }
            Applied::Switches(wanted.into_iter().map(|(name, _)| name).collect())
        }
        Kind::BuiltIn => Applied::BuiltIn,
        _ => Applied::Unknown,
    })
}

#[derive(Debug, Serialize)]
pub(crate) struct View {
    pub family: Family,
    pub kind: Kind,
    pub installed: bool,
    pub preset: bool,
    pub file: Option<String>,
    pub exists: bool,
    pub restorable: bool,
    pub sensitivity: Option<f64>,
    pub own: Vec<String>,
    pub taken: Option<&'static str>,
    pub running: bool,
    pub live: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    const FILE_FAMILIES: [Family; 6] = [
        Family::Larp,
        Family::Mandy,
        Family::Darner,
        Family::Vodka,
        Family::Tequila,
        Family::Victory,
    ];

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("dvr-controls-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn pairs(text: &str) -> Vec<(&str, &str)> {
        text.lines()
            .map(|line| line.split_once(" = ").unwrap_or_else(|| panic!("{line:?}")))
            .collect()
    }

    fn get<'a>(text: &'a str, key: &str) -> &'a str {
        pairs(text)
            .into_iter()
            .find(|(name, _)| *name == key)
            .unwrap_or_else(|| panic!("no {key}"))
            .1
    }

    fn tokens(value: &str) -> Vec<String> {
        value
            .split(',')
            .map(|token| token.trim().to_ascii_uppercase())
            .collect()
    }

    fn letter(name: &str) -> bool {
        name.len() == 1 && name.as_bytes()[0].is_ascii_alphanumeric()
    }

    fn hex(name: &str) -> bool {
        name.strip_prefix("0X")
            .is_some_and(|hex| u8::from_str_radix(hex, 16).is_ok_and(|v| v > 0 && v < 255))
    }

    const VODKA_KEYS: &[&str] = &[
        "MOUSE1",
        "LMB",
        "LEFTMOUSE",
        "MOUSE2",
        "RMB",
        "RIGHTMOUSE",
        "MOUSE3",
        "MMB",
        "MOUSE4",
        "XBUTTON1",
        "MOUSE5",
        "XBUTTON2",
        "WHEELUP",
        "WHEELDOWN",
        "BACKSPACE",
        "BACK",
        "TAB",
        "ENTER",
        "RETURN",
        "SHIFT",
        "LSHIFT",
        "LEFT_SHIFT",
        "LEFTSHIFT",
        "RSHIFT",
        "RIGHT_SHIFT",
        "RIGHTSHIFT",
        "CTRL",
        "CONTROL",
        "LCTRL",
        "LCONTROL",
        "LEFT_CTRL",
        "LEFTCTRL",
        "RCTRL",
        "RCONTROL",
        "RIGHT_CTRL",
        "RIGHTCTRL",
        "ALT",
        "MENU",
        "LALT",
        "LMENU",
        "LEFT_ALT",
        "LEFTALT",
        "RALT",
        "RMENU",
        "RIGHT_ALT",
        "RIGHTALT",
        "CAPSLOCK",
        "CAPS",
        "ESC",
        "ESCAPE",
        "SPACE",
        "SPACEBAR",
        "PAGEUP",
        "PGUP",
        "PAGEDOWN",
        "PGDN",
        "END",
        "HOME",
        "LEFT",
        "ARROW_LEFT",
        "UP",
        "ARROW_UP",
        "RIGHT",
        "ARROW_RIGHT",
        "DOWN",
        "ARROW_DOWN",
        "INSERT",
        "INS",
        "DELETE",
        "DEL",
        "NUM0",
        "NUMPAD0",
        "NUM1",
        "NUMPAD1",
        "NUM2",
        "NUMPAD2",
        "NUM3",
        "NUMPAD3",
        "NUM4",
        "NUMPAD4",
        "NUM5",
        "NUMPAD5",
        "NUM6",
        "NUMPAD6",
        "NUM7",
        "NUMPAD7",
        "NUM8",
        "NUMPAD8",
        "NUM9",
        "NUMPAD9",
        "F1",
        "F2",
        "F3",
        "F4",
        "F5",
        "F6",
        "F7",
        "F8",
        "F9",
        "F10",
        "F11",
        "F12",
        "SEMICOLON",
        "EQUALS",
        "PLUS",
        "COMMA",
        "MINUS",
        "PERIOD",
        "DOT",
        "SLASH",
        "GRAVE",
        "TILDE",
        "LBRACKET",
        "BACKSLASH",
        "RBRACKET",
        "QUOTE",
        "APOSTROPHE",
    ];

    const VODKA_FLAGS: &[&str] = &[
        "ENABLED",
        "NATIVEAIM",
        "MENUMOUSE",
        "INVERTY",
        "AUTOPADLAYOUT",
        "KEYBOARDDRIVING",
        "NATIVEACTIONS",
        "WHEELWEAPONSWITCH",
    ];

    const VODKA_SINGLE: &[&str] = &[
        "HEADLIGHTS",
        "QUICKTHROW",
        "SWITCHSHOULDER",
        "DIVE",
        "VEHICLEAIM",
        "HORN",
        "HANDBRAKE",
        "AIRCRAFTYAWLEFT",
        "AIRCRAFTYAWRIGHT",
        "AIRCRAFTGEAR",
        "RIGHTSTICKMOUSE",
    ];

    const PAD_BUTTONS: &[&str] = &[
        "A",
        "B",
        "X",
        "Y",
        "LB",
        "RB",
        "LS",
        "RS",
        "MENU",
        "VIEW",
        "DPADUP",
        "DPADDOWN",
        "DPADLEFT",
        "DPADRIGHT",
    ];

    const VODKA_AXES: &[&str] = &[
        "LT",
        "RT",
        "MOVELEFT",
        "MOVERIGHT",
        "MOVEDOWN",
        "MOVEUP",
        "LOOKLEFT",
        "LOOKRIGHT",
        "LOOKDOWN",
        "LOOKUP",
        "AIRCRAFTPITCHFORWARD",
        "AIRCRAFTPITCHBACK",
    ];

    fn vodka_key(name: &str) -> bool {
        letter(name) || hex(name) || VODKA_KEYS.contains(&name)
    }

    fn vodka_problem(action: &str, value: &str) -> Option<String> {
        let action = action.to_ascii_uppercase();
        let upper = value.trim().to_ascii_uppercase();
        let keys_ok = |value: &str| {
            matches!(value, "" | "NONE" | "UNBOUND" | "OFF")
                || tokens(value).iter().all(|token| vodka_key(token))
        };
        let ok = if VODKA_FLAGS.contains(&action.as_str()) {
            matches!(
                upper.as_str(),
                "1" | "ON" | "TRUE" | "YES" | "0" | "OFF" | "FALSE" | "NO"
            )
        } else if matches!(
            action.as_str(),
            "SENSITIVITY" | "AIMSENSITIVITY" | "MOUSESENSITIVITY"
        ) {
            positive(value).is_some()
        } else if action == "SPRINTMODE" {
            matches!(
                upper.as_str(),
                "CLICK" | "HOLD" | "HOLDLS" | "TAP" | "TAPA" | "HOLDA"
            )
        } else if action == "PROMPTS" {
            matches!(
                upper.as_str(),
                "AUTO" | "KEYS" | "KEYCAPS" | "KEYBOARD" | "KB" | "XBOX" | "PLAYSTATION"
            )
        } else if action == "VEHICLEAUTOCENTER" {
            matches!(
                upper.as_str(),
                "0" | "OFF"
                    | "FALSE"
                    | "NO"
                    | "NEVER"
                    | "AUTO"
                    | "DELAY"
                    | "PC"
                    | "1"
                    | "ON"
                    | "TRUE"
                    | "YES"
                    | "STOCK"
            )
        } else if VODKA_SINGLE.contains(&action.as_str()) {
            !value.contains(',') && keys_ok(&upper)
        } else if action == "FOCUS"
            || action == "SPRINT"
            || PAD_BUTTONS.contains(&action.as_str())
            || VODKA_AXES.contains(&action.as_str())
        {
            keys_ok(&upper)
        } else {
            return Some(format!("{action} is not an action Vodka reads"));
        };
        (!ok).then(|| format!("{action} = {value} does not parse in Vodka"))
    }

    const STRICT_KEYS: &[&str] = &[
        "MOUSE1",
        "MOUSE2",
        "MOUSE3",
        "MOUSE4",
        "MOUSE5",
        "BACKSPACE",
        "TAB",
        "ENTER",
        "SHIFT",
        "CTRL",
        "ALT",
        "ESC",
        "SPACE",
        "LEFT",
        "UP",
        "RIGHT",
        "DOWN",
    ];

    const STRICT_AXES: &[&str] = &["LT", "RT", "MOVELEFT", "MOVERIGHT", "MOVEDOWN", "MOVEUP"];

    fn strict_problem(action: &str, value: &str) -> Option<String> {
        let action = action.to_ascii_uppercase();
        if action == "SENSITIVITY" {
            return positive(value)
                .is_none()
                .then(|| format!("{action} = {value}"));
        }
        if !PAD_BUTTONS.contains(&action.as_str()) && !STRICT_AXES.contains(&action.as_str()) {
            return Some(format!(
                "{action} turns mouse and keyboard off in the strict parser"
            ));
        }
        tokens(value)
            .iter()
            .find(|token| !(letter(token) || hex(token) || STRICT_KEYS.contains(&token.as_str())))
            .map(|token| format!("{token} turns mouse and keyboard off in the strict parser"))
    }

    const LARP_KEYS: &[&str] = &[
        "MOUSE1",
        "MOUSE2",
        "MOUSE3",
        "MOUSE4",
        "MOUSE5",
        "LMB",
        "RMB",
        "MMB",
        "XBUTTON1",
        "XBUTTON2",
        "SPACE",
        "SHIFT",
        "LSHIFT",
        "RSHIFT",
        "CTRL",
        "LCTRL",
        "RCTRL",
        "ALT",
        "LALT",
        "RALT",
        "TAB",
        "ENTER",
        "ESC",
        "BACKSPACE",
        "UP",
        "DOWN",
        "LEFT",
        "RIGHT",
        "CAPSLOCK",
        "INSERT",
        "DELETE",
        "HOME",
        "END",
        "PAGEUP",
        "PAGEDOWN",
        "F1",
        "F2",
        "F3",
        "F4",
        "F5",
        "F6",
        "F7",
        "F8",
        "F9",
        "F10",
        "F11",
        "F12",
        "NUM0",
        "NUM1",
        "NUM2",
        "NUM3",
        "NUM4",
        "NUM5",
        "NUM6",
        "NUM7",
        "NUM8",
        "NUM9",
        "NUMADD",
        "NUMSUBTRACT",
        "NUMMULTIPLY",
        "NUMDIVIDE",
        "NUMDECIMAL",
        "COMMA",
        "PERIOD",
        "MINUS",
        "EQUALS",
        "SLASH",
        "SEMICOLON",
        "LBRACKET",
        "RBRACKET",
        "BACKSLASH",
        "GRAVE",
        "QUOTE",
        "NONE",
    ];

    const LARP_BINDINGS: &[&str] = &[
        "move_up",
        "move_down",
        "move_left",
        "move_right",
        "sprint",
        "confirm",
        "jump",
        "melee",
        "reload",
        "cancel",
        "enter_vehicle",
        "interact",
        "weapon_wheel",
        "cover",
        "crouch",
        "look_behind",
        "focus",
        "view",
        "menu",
        "pause",
        "map",
        "dpad_up",
        "dpad_down",
        "dpad_left",
        "dpad_right",
        "shoot_key",
        "aim_key",
        "handbrake",
        "right_stick_mouse",
        "right_stick_up",
        "right_stick_down",
        "right_stick_left",
        "right_stick_right",
        "walk",
        "horn",
        "radio_wheel",
        "headlights",
        "left_stick_drag",
        "right_stick_drag",
        "flight_throttle_up",
        "flight_throttle_down",
        "flight_yaw_left",
        "flight_yaw_right",
        "flight_pitch_down",
        "flight_pitch_up",
        "flight_roll_left",
        "flight_roll_right",
        "flight_fire",
        "flight_gear",
    ];

    fn larp_problem(family: Family, action: &str, value: &str) -> Option<String> {
        let darner = family == Family::Darner;
        let ok = match action {
            "profile" if darner => matches!(value, "darner" | "classic" | "modern" | "custom"),
            "profile" => matches!(value, "classic" | "modern" | "default" | "custom"),
            "pad_layout" | "smooth_steering" | "wheel_phone_back" if darner => false,
            "pad_layout" => matches!(value, "default" | "classic"),
            "enabled" => darner && matches!(value, "0" | "1"),
            "vehicle_auto_center" => matches!(value, "0" | "1" | "auto"),
            "sensitivity" => positive(value).is_some_and(valid_sensitivity),
            "ads_sensitivity" => positive(value).is_some_and(|v| (0.1..=2.0).contains(&v)),
            "smooth_steering" => {
                matches!(value, "0" | "1")
                    || value
                        .parse::<u32>()
                        .is_ok_and(|ms| (30..=500).contains(&ms))
            }
            "invert_y" | "wheel_invert" | "keyboard_driving" | "wheel_phone_back" | "lmb_melee"
            | "flight_mouse" => matches!(value, "0" | "1"),
            binding if LARP_BINDINGS.contains(&binding) => tokens(value)
                .iter()
                .all(|token| letter(token) || hex(token) || LARP_KEYS.contains(&token.as_str())),
            other => return Some(format!("{other} is not a controls.ini name")),
        };
        (!ok).then(|| format!("{action} = {value}"))
    }

    #[test]
    fn every_preset_is_plain_key_value_lines() {
        for family in FILE_FAMILIES {
            let text = family.template().unwrap();
            assert!(!text.starts_with('\u{FEFF}'), "{family:?}");
            assert!(!text.contains('\r'), "{family:?}");
            assert!(
                text.ends_with('\n') && !text.ends_with("\n\n"),
                "{family:?}"
            );
            let mut seen = BTreeSet::new();
            for line in text.lines() {
                assert!(
                    !line.starts_with([';', '#', '[']) && !line.contains(['#', ';']),
                    "{family:?}: {line:?}"
                );
                let (key, value) = line.split_once(" = ").unwrap();
                assert!(
                    !key.is_empty() && key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'),
                    "{family:?}: {line:?}"
                );
                assert!(
                    !value.is_empty() && value.trim() == value && !value.contains(" = "),
                    "{family:?}: {line:?}"
                );
                assert!(
                    seen.insert(key.to_ascii_lowercase()),
                    "{family:?}: {key} twice"
                );
            }
            assert!(family.path_var().is_some() && family.file_name().is_some());
            assert_eq!(family.kind(), Kind::File);
        }
        for family in [Family::VictoryNative, Family::Revictory, Family::Unknown] {
            assert_eq!(family.template(), None);
            assert_eq!(family.path_var(), None);
        }
        assert_eq!(LARP.lines().count(), 61);
        assert_eq!(DARNER.lines().count(), 59);
        assert_eq!(VODKA.lines().count(), 52);
        assert_eq!(TEQUILA.lines().count(), 46);
        assert_eq!(VICTORY.lines().count(), 21);
    }

    #[test]
    fn the_strict_victory_file_is_exactly_what_its_parser_takes() {
        assert_eq!(
            VICTORY,
            "Sensitivity = 0.045\nMoveUp = W\nMoveDown = S\nMoveLeft = A\nMoveRight = D\nRT = Mouse1\nLT = Mouse2\nA = Shift, Enter\nX = Space\nB = R, Backspace\nY = F\nLB = Tab\nRB = Q\nLS = Ctrl\nRS = C, Mouse3\nView = V\nMenu = Esc, P\nDpadUp = Up\nDpadDown = Down\nDpadLeft = Left, G\nDpadRight = Right, E\n"
        );
        for (action, value) in pairs(VICTORY) {
            assert_eq!(strict_problem(action, value), None);
        }
        assert!(strict_problem("Focus", "CapsLock").is_some());
        assert!(strict_problem("Y", "none").is_some());
        assert!(strict_problem("Y", "CapsLock").is_some());
    }

    #[test]
    fn the_vodka_and_tequila_files_parse_as_vodka_reads_them() {
        for family in [Family::Vodka, Family::Tequila] {
            for (action, value) in pairs(family.template().unwrap()) {
                assert_eq!(vodka_problem(action, value), None, "{family:?}");
            }
        }
        assert!(vodka_problem("MoveUp", "Wheel").is_some());
        assert!(vodka_problem("Jump", "Space").is_some());
        assert!(vodka_problem("Horn", "E, N").is_some());
        let newer = [
            "AutoPadLayout",
            "Horn",
            "AircraftPitchForward",
            "AircraftPitchBack",
            "AircraftGear",
            "Prompts",
        ];
        let stock: BTreeSet<&str> = [
            "W",
            "S",
            "A",
            "D",
            "MOUSE1",
            "MOUSE2",
            "SHIFT",
            "ENTER",
            "R",
            "BACKSPACE",
            "SPACE",
            "X",
            "F",
            "TAB",
            "Q",
            "MOUSE5",
            "CTRL",
            "C",
            "MOUSE3",
            "CAPSLOCK",
            "MOUSE4",
            "ESC",
            "V",
            "UP",
            "DOWN",
            "LEFT",
            "E",
            "RIGHT",
            "I",
            "K",
            "J",
            "L",
            "H",
            "G",
            "ALT",
            "P",
            "NONE",
        ]
        .into_iter()
        .collect();
        for (action, value) in pairs(TEQUILA) {
            assert!(!newer.contains(&action), "Tequila skips {action}");
            let settings = matches!(
                action,
                "Enabled"
                    | "NativeAim"
                    | "AimSensitivity"
                    | "Sensitivity"
                    | "InvertY"
                    | "MenuMouse"
                    | "KeyboardDriving"
                    | "VehicleAutoCenter"
                    | "NativeActions"
                    | "WheelWeaponSwitch"
                    | "SprintMode"
            );
            if !settings {
                for token in tokens(value) {
                    assert!(stock.contains(token.as_str()), "{action} = {value}");
                }
            }
        }
    }

    #[test]
    fn the_larpcity_and_darner_files_use_names_controls_ini_knows() {
        for family in [Family::Larp, Family::Darner] {
            for (action, value) in pairs(family.template().unwrap()) {
                assert_eq!(larp_problem(family, action, value), None, "{family:?}");
            }
        }
        assert_eq!(get(DARNER, "enabled"), "1");
        let newer = ["pad_layout", "smooth_steering", "wheel_phone_back"];
        let without: Vec<(&str, &str)> = pairs(LARP)
            .into_iter()
            .filter(|(key, _)| !newer.contains(key))
            .collect();
        let darner: Vec<(&str, &str)> = pairs(DARNER)
            .into_iter()
            .filter(|(key, _)| *key != "enabled")
            .collect();
        assert_eq!(without, darner);
        assert!(larp_problem(Family::Larp, "jump", "SPACEBAR").is_some());
        assert!(larp_problem(Family::Larp, "enabled", "1").is_some());
        assert!(larp_problem(Family::Darner, "pad_layout", "classic").is_some());
    }

    #[test]
    fn the_presets_put_gta_v_keys_on_the_classic_controller_layout() {
        for text in [LARP, DARNER] {
            for (key, value) in [
                ("profile", "custom"),
                ("sprint", "SHIFT"),
                ("jump", "SPACE"),
                ("reload", "R"),
                ("crouch", "CTRL"),
                ("enter_vehicle", "F"),
                ("interact", "E"),
                ("weapon_wheel", "TAB"),
                ("cover", "Q"),
                ("look_behind", "C"),
                ("focus", "CAPSLOCK"),
                ("menu", "ESC"),
                ("pause", "P"),
                ("handbrake", "SPACE"),
                ("horn", "E"),
                ("radio_wheel", "Q"),
                ("headlights", "H"),
                ("flight_pitch_down", "NUM8, I"),
                ("flight_pitch_up", "NUM5, K"),
                ("flight_roll_left", "NUM4, J"),
                ("flight_roll_right", "NUM6, L"),
                ("flight_gear", "G"),
                ("vehicle_auto_center", "auto"),
                ("keyboard_driving", "1"),
                ("sensitivity", "1.0"),
                ("ads_sensitivity", "1.0"),
            ] {
                assert_eq!(get(text, key), value, "{key}");
            }
        }
        assert_eq!(get(LARP, "pad_layout"), "classic");
        assert_eq!(get(LARP, "smooth_steering"), "1");
        for text in [VODKA, TEQUILA] {
            for (key, value) in [
                ("Enabled", "1"),
                ("NativeAim", "1"),
                ("AimSensitivity", "0.0015"),
                ("KeyboardDriving", "1"),
                ("VehicleAutoCenter", "auto"),
                ("A", "Shift, Enter"),
                ("B", "R, Backspace"),
                ("X", "Space"),
                ("Y", "F"),
                ("LB", "Tab"),
                ("RB", "Q, Mouse5"),
                ("LS", "Ctrl"),
                ("RS", "C, Mouse3"),
                ("Menu", "Esc, P"),
                ("Headlights", "H"),
                ("QuickThrow", "G"),
                ("Handbrake", "Space"),
                ("RT", "Mouse1"),
                ("LT", "Mouse2"),
                ("Focus", "CapsLock, Mouse4"),
            ] {
                assert_eq!(get(text, key), value, "{key}");
            }
        }
        for (key, value) in [
            ("AutoPadLayout", "0"),
            ("Prompts", "keys"),
            ("Horn", "E"),
            ("AircraftPitchForward", "Num8, Shift"),
            ("AircraftPitchBack", "Num5, Ctrl"),
            ("AircraftGear", "G"),
            ("MoveLeft", "A, Num4"),
            ("MoveRight", "D, Num6"),
        ] {
            assert_eq!(get(VODKA, key), value, "{key}");
        }
    }

    #[test]
    fn the_family_follows_the_names_inside_the_program() {
        let cases: [(&[&str], &str, Family); 11] = [
            (
                &["LEONIDA_CONTROLS_INI", "LEONIDA_CONTROLS"],
                "leonida",
                Family::Mandy,
            ),
            (
                &["LARP_CONTROLS_INI", "LARP_MOUSE_CAMERA"],
                "larp",
                Family::Larp,
            ),
            (
                &["LARP_MNK_BINDINGS", "AutoPadLayout"],
                "vodka",
                Family::Vodka,
            ),
            (&["LARP_MNK_BINDINGS"], "tequila", Family::Tequila),
            (&["DARNER_CONTROLS_INI"], "darner", Family::Darner),
            (
                &["DARNER_CONTROLS_INI", "LARP_CONTROLS_INI"],
                "darner",
                Family::Darner,
            ),
            (
                &["DARNER_CONTROLS_INI", "LARP_CONTROLS_INI"],
                "larp",
                Family::Larp,
            ),
            (
                &["VICTORY_NATIVE_KEYS", "VICTORY_MNK_BINDINGS"],
                "victory",
                Family::VictoryNative,
            ),
            (
                &["VICTORY_KBM_GTA", "VICTORY_MOUSE_CAMERA"],
                "victory",
                Family::Revictory,
            ),
            (&["VICTORY_MNK_BINDINGS"], "victory", Family::Victory),
            (&[], "victory", Family::Unknown),
        ];
        for (names, program, wanted) in cases {
            assert_eq!(detect(names, program), wanted, "{names:?}");
        }
        let dir = temp("detect");
        let vodka = dir.join("vodka.exe");
        std::fs::write(
            &vodka,
            b"MZ..LARP_DATA_DIR..LARP_MNK_BINDINGS..AutoPadLayout = 1..LARP_CONTROLS..",
        )
        .unwrap();
        assert_eq!(family_of(&vodka), Family::Vodka);
        assert!(reads(&vodka, "LARP_CONTROLS"));
        assert!(!reads(&vodka, "LARP_MOUSE_CAMERA"));
        assert!(!reads(&vodka, "LARP_KEYBOARD_DRIVING"));
        assert!(reads(&vodka, "LARP_SOMETHING_ELSE"));
        let missing = dir.join("missing.exe");
        assert_eq!(family_of(&missing), Family::Unknown);
        assert!(reads(&missing, "LARP_MOUSE_CAMERA"));
        assert_eq!(
            scan(b"xxLARP_CONTROLS_INIyyVICTORY_MOUSE_CAMERA_SENS"),
            vec!["LARP_CONTROLS_INI", "VICTORY_MOUSE_CAMERA", "LARP_CONTROLS"]
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn one_line_changes_keep_the_rest_of_the_file() {
        let text = "\u{FEFF}sensitivity = 0.5 ; mine\r\njump = SPACE\r\n";
        let changed = with_value(text, &["sensitivity"], "0.8");
        assert_eq!(
            changed,
            "\u{FEFF}sensitivity = 0.8 ; mine\r\njump = SPACE\r\n"
        );
        assert_eq!(value_of(&changed, &["sensitivity"]).as_deref(), Some("0.8"));
        let twice = "AimSensitivity = 0.001\nMoveUp = W\nmousesensitivity = 0.002\n";
        assert_eq!(
            with_value(twice, &["AimSensitivity", "MouseSensitivity"], "0.003"),
            "AimSensitivity = 0.001\nMoveUp = W\nmousesensitivity = 0.003\n"
        );
        assert_eq!(
            value_of(twice, &["AimSensitivity", "MouseSensitivity"]).as_deref(),
            Some("0.002")
        );
        assert_eq!(
            with_value("MoveUp = W", &["Sensitivity"], "0.09"),
            "MoveUp = W\nSensitivity = 0.09\n"
        );
        assert_eq!(with_value("", &["sensitivity"], "2"), "sensitivity = 2\n");
        assert_eq!(
            with_value("a = 1\r\nb = 2", &["c"], "3"),
            "a = 1\r\nb = 2\r\nc = 3\r\n"
        );
        let commented = "; sensitivity = 9\n# sensitivity = 8\n[controls]\n";
        assert_eq!(value_of(commented, &["sensitivity"]), None);
        assert_eq!(
            with_value(commented, &["sensitivity"], "1.5"),
            "; sensitivity = 9\n# sensitivity = 8\n[controls]\nsensitivity = 1.5\n"
        );
    }

    #[test]
    fn sensitivity_is_written_in_each_ports_own_unit() {
        assert_eq!(sensitivity(LARP, Family::Larp), Some(1.0));
        assert_eq!(sensitivity(VODKA, Family::Vodka), Some(1.0));
        assert_eq!(sensitivity(VICTORY, Family::Victory), Some(1.0));
        assert_eq!(sensitivity("MoveUp = W\n", Family::Victory), Some(1.0));
        assert_eq!(sensitivity("sensitivity = x\n", Family::Larp), None);
        assert_eq!(sensitivity(LARP, Family::Revictory), None);
        let larp = with_sensitivity(LARP, Family::Larp, 0.44).unwrap();
        assert_eq!(get(&larp, "sensitivity"), "0.44");
        assert_eq!(sensitivity(&larp, Family::Larp), Some(0.44));
        let vodka = with_sensitivity(VODKA, Family::Vodka, 0.44).unwrap();
        assert_eq!(get(&vodka, "AimSensitivity"), "0.00066");
        assert_eq!(get(&vodka, "Sensitivity"), "0.135");
        assert_eq!(sensitivity(&vodka, Family::Vodka), Some(0.44));
        let victory = with_sensitivity(VICTORY, Family::Victory, 2.0).unwrap();
        assert_eq!(get(&victory, "Sensitivity"), "0.09");
        assert_eq!(sensitivity(&victory, Family::Victory), Some(2.0));
        for multiplier in [MIN_SENSITIVITY, 1.0, MAX_SENSITIVITY] {
            assert!(valid_sensitivity(multiplier));
            let vodka = with_sensitivity(VODKA, Family::Vodka, multiplier).unwrap();
            let aim = positive(get(&vodka, "AimSensitivity")).unwrap();
            assert!((0.00005..=0.05).contains(&aim), "{aim}");
            assert_eq!(
                vodka_problem("AimSensitivity", get(&vodka, "AimSensitivity")),
                None
            );
        }
        for wrong in [0.0, 0.049, 10.01, f64::NAN, f64::INFINITY, -1.0] {
            assert!(!valid_sensitivity(wrong), "{wrong}");
        }
        assert_eq!(plain_sensitivity(1.0), "1");
        assert_eq!(plain_sensitivity(0.05), "0.05");
        assert_eq!(plain_sensitivity(10.0), "10");
    }

    #[test]
    fn turning_the_preset_on_writes_the_file_only_when_it_is_missing() {
        let dir = temp("ensure");
        let path = ensure(&dir, Family::Vodka).unwrap();
        assert_eq!(path, dir.join("bindings.ini"));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), VODKA);
        std::fs::write(&path, "AimSensitivity = 0.001\n").unwrap();
        ensure(&dir, Family::Vodka).unwrap();
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "AimSensitivity = 0.001\n",
            "edits made in the port's own menu are kept"
        );
        assert!(backups(&path).is_empty());
        assert_eq!(
            ensure(&dir, Family::Larp).unwrap(),
            dir.join("controls.ini")
        );
        assert!(ensure(&dir, Family::Unknown).is_err());
        assert!(ensure(&dir, Family::VictoryNative).is_err());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn reset_keeps_a_backup_and_the_players_sensitivity() {
        let dir = temp("reset");
        let path = dir.join("controls.ini");
        let mine = "sensitivity = 0.4\njump = B\nsprint = SPACE\n";
        std::fs::write(&path, mine).unwrap();
        assert_eq!(reset(&dir, Family::Larp).unwrap(), path);
        let fresh = std::fs::read_to_string(&path).unwrap();
        assert_eq!(fresh, with_value(LARP, &["sensitivity"], "0.4"));
        let kept = backups(&path);
        assert_eq!(kept.len(), 1);
        assert_eq!(std::fs::read_to_string(&kept[0]).unwrap(), mine);
        assert!(kept[0]
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("controls.ini.bak-"));
        reset(&dir, Family::Larp).unwrap();
        assert_eq!(
            backups(&path).len(),
            1,
            "an unchanged file is not copied again"
        );
        std::fs::remove_file(&path).unwrap();
        reset(&dir, Family::Larp).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), LARP);
        assert_eq!(backups(&path).len(), 1);
        assert!(!dir.join("controls.ini.part").exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn restore_brings_back_the_last_different_file_without_losing_the_current_one() {
        let dir = temp("restore");
        let path = dir.join("bindings.ini");
        assert_eq!(restorable(&path), None);
        assert_eq!(restore(&path).unwrap(), None);
        let mine = "AimSensitivity = 0.0009\nX = Space, X\n";
        std::fs::write(&path, mine).unwrap();
        reset(&dir, Family::Vodka).unwrap();
        let fresh = std::fs::read_to_string(&path).unwrap();
        assert_eq!(fresh, with_value(VODKA, &["AimSensitivity"], "0.0009"));
        assert!(restorable(&path).is_some());
        restore(&path).unwrap().unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), mine);
        assert_eq!(backups(&path).len(), 2, "the reset file was kept too");
        restore(&path).unwrap().unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), fresh);
        restore(&path).unwrap().unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), mine);
        assert_eq!(
            backups(&path).len(),
            2,
            "going back and forth makes no new copies"
        );
        std::fs::remove_file(&path).unwrap();
        restore(&path).unwrap().unwrap();
        assert!(path.is_file());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn backups_are_never_duplicated_and_the_newest_five_are_kept() {
        let dir = temp("backups");
        let path = dir.join("controls.ini");
        assert_eq!(backup(&path).unwrap(), None);
        for n in 0..7 {
            std::fs::write(&path, format!("sensitivity = {n}\n")).unwrap();
            backup(&path).unwrap().unwrap();
        }
        let kept = backups(&path);
        assert_eq!(kept.len(), KEEP_BACKUPS);
        let texts: Vec<String> = kept
            .iter()
            .map(|file| std::fs::read_to_string(file).unwrap())
            .collect();
        assert_eq!(texts.first().unwrap(), "sensitivity = 2\n");
        assert_eq!(texts.last().unwrap(), "sensitivity = 6\n");
        std::fs::write(&path, "sensitivity = 4\n").unwrap();
        let same = backup(&path).unwrap().unwrap();
        assert_eq!(std::fs::read_to_string(same).unwrap(), "sensitivity = 4\n");
        assert_eq!(backups(&path).len(), KEEP_BACKUPS);
        std::fs::write(dir.join("other.ini.bak-1"), "x").unwrap();
        assert_eq!(backups(&path).len(), KEEP_BACKUPS);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_players_own_key_files_are_found_and_never_written() {
        let root = temp("own");
        let bin = root.join("Vodka").join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        let exe = bin.join("vodka.exe");
        std::fs::write(&exe, b"MZ").unwrap();
        let data = root.join("data");
        std::fs::create_dir_all(data.join("larp")).unwrap();
        let package = root.join("Vodka").join("bindings.ini");
        let beside = bin.join("bindings.ini");
        let in_data = data.join("larp").join("bindings.ini");
        for (file, text) in [
            (&package, "X = Space\n"),
            (&beside, "X = X\n"),
            (&in_data, "Y = F\n"),
        ] {
            std::fs::write(file, text).unwrap();
        }
        assert_eq!(
            own_files(Family::Vodka, &exe, Some(&data), None),
            vec![package.clone(), beside.clone(), in_data.clone()]
        );
        assert!(own_files(Family::Victory, &exe, Some(&data), None).is_empty());
        let home = root.join("victory");
        std::fs::create_dir_all(&home).unwrap();
        std::fs::write(home.join("bindings.ini"), "A = Shift\n").unwrap();
        assert_eq!(
            own_files(Family::Victory, &exe, None, Some(&home)),
            vec![home.join("bindings.ini")]
        );
        let larp_root = root.join("Larp");
        let larp_bin = larp_root.join("bin");
        std::fs::create_dir_all(larp_root.join("data").join("7952987A")).unwrap();
        std::fs::create_dir_all(&larp_bin).unwrap();
        let larp = larp_bin.join("larp.exe");
        std::fs::write(&larp, b"MZ").unwrap();
        let profile = larp_root.join("data").join("7952987A").join("controls.ini");
        std::fs::write(&profile, "jump = B\n").unwrap();
        std::fs::write(data.join("controls.ini"), "jump = B\n").unwrap();
        assert_eq!(
            own_files(Family::Larp, &larp, Some(&data), None),
            vec![profile.clone(), data.join("controls.ini")]
        );
        assert_eq!(
            own_files(Family::Darner, &larp, Some(&data), None),
            vec![profile.clone()]
        );
        assert!(own_files(Family::Unknown, &larp, Some(&data), None).is_empty());
        let dvr = root.join("dvr");
        for family in [Family::Vodka, Family::Larp] {
            ensure(&dvr, family).unwrap();
            reset(&dvr, family).unwrap();
        }
        assert_eq!(std::fs::read_to_string(&package).unwrap(), "X = Space\n");
        assert_eq!(std::fs::read_to_string(&beside).unwrap(), "X = X\n");
        assert_eq!(std::fs::read_to_string(&in_data).unwrap(), "Y = F\n");
        assert_eq!(std::fs::read_to_string(&profile).unwrap(), "jump = B\n");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_switch_that_names_the_key_file_takes_it() {
        assert_eq!(
            taken(
                Family::Vodka,
                "LARP_LOG=info\nLARP_MNK_BINDINGS=D:\\keys\\mine.ini"
            ),
            Some("LARP_MNK_BINDINGS")
        );
        assert_eq!(
            taken(
                Family::Vodka,
                "LARP_MNK_BINDINGS=D:\\keys\\mine.ini\nLARP_MNK_BINDINGS="
            ),
            None
        );
        assert_eq!(
            taken(
                Family::Larp,
                "LARP_CONTROLS_INI=\\\\203.0.113.5\\s\\controls.ini"
            ),
            None
        );
        assert_eq!(
            taken(Family::Victory, "VICTORY_MNK_BINDINGS=C:\\v\\bindings.ini"),
            Some("VICTORY_MNK_BINDINGS")
        );
        assert_eq!(
            taken(Family::Darner, "DARNER_CONTROLS_INI=C:\\d\\controls.ini"),
            None
        );
        assert_eq!(taken(Family::Revictory, "VICTORY_KBM_GTA=1"), None);
    }

    fn env(command: &Command, name: &str) -> Option<String> {
        command
            .get_envs()
            .find(|(key, _)| *key == name)
            .and_then(|(_, value)| value)
            .map(|value| value.to_string_lossy().into_owned())
    }

    #[test]
    fn the_players_or_a_found_key_file_wins_over_the_preset() {
        let root = temp("apply");
        let dvr = root.join("dvr");
        let vodka = root.join("vodka.exe");
        std::fs::write(
            &vodka,
            b"MZ..LARP_DATA_DIR..LARP_MNK_BINDINGS..AutoPadLayout..",
        )
        .unwrap();
        let file = dvr.join("bindings.ini");
        let ours = Some(file.to_string_lossy().into_owned());
        let mut plain = Command::new(&vodka);
        assert_eq!(
            apply(&dvr, &vodka, &mut plain).unwrap(),
            Applied::File {
                var: "LARP_MNK_BINDINGS",
                path: file.clone()
            }
        );
        assert_eq!(env(&plain, "LARP_MNK_BINDINGS"), ours);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), VODKA);
        let mine = "D:\\Games\\Vodka\\bindings.ini";
        let mut own = Command::new(&vodka);
        own.env("LARP_MNK_BINDINGS", mine);
        assert_eq!(
            apply(&dvr, &vodka, &mut own).unwrap(),
            Applied::Kept("LARP_MNK_BINDINGS")
        );
        assert_eq!(env(&own, "LARP_MNK_BINDINGS").as_deref(), Some(mine));
        let mut emptied = Command::new(&vodka);
        emptied.env("LARP_MNK_BINDINGS", "");
        apply(&dvr, &vodka, &mut emptied).unwrap();
        assert_eq!(env(&emptied, "LARP_MNK_BINDINGS"), ours);
        let mut removed = Command::new(&vodka);
        removed.env_remove("LARP_MNK_BINDINGS");
        apply(&dvr, &vodka, &mut removed).unwrap();
        assert_eq!(env(&removed, "LARP_MNK_BINDINGS"), ours);
        let revictory = root.join("revictory.exe");
        std::fs::write(&revictory, b"MZ..VICTORY_KBM_GTA..VICTORY_MOUSE_CAMERA..").unwrap();
        let mut switches = Command::new(&revictory);
        switches.env("VICTORY_MOUSE_CAMERA", "stick");
        assert_eq!(
            apply(&dvr, &revictory, &mut switches).unwrap(),
            Applied::Switches(vec!["VICTORY_KBM_GTA"])
        );
        assert_eq!(env(&switches, "VICTORY_KBM_GTA").as_deref(), Some("1"));
        assert_eq!(
            env(&switches, "VICTORY_MOUSE_CAMERA").as_deref(),
            Some("stick")
        );
        let native = root.join("native.exe");
        std::fs::write(&native, b"MZ..VICTORY_NATIVE_KEYS..").unwrap();
        let mut built_in = Command::new(&native);
        assert_eq!(
            apply(&dvr, &native, &mut built_in).unwrap(),
            Applied::BuiltIn
        );
        assert_eq!(built_in.get_envs().count(), 0);
        let other = root.join("other.exe");
        std::fs::write(&other, b"MZ..VICTORY_DATA_DIR..").unwrap();
        let mut unknown = Command::new(&other);
        assert_eq!(apply(&dvr, &other, &mut unknown).unwrap(), Applied::Unknown);
        assert_eq!(unknown.get_envs().count(), 0);
        for applied in [
            Applied::Kept("LARP_MNK_BINDINGS"),
            Applied::BuiltIn,
            Applied::Unknown,
            Applied::Switches(Vec::new()),
        ] {
            assert!(applied.line().starts_with("GTA V") || applied.line().starts_with("This port"));
        }
        let _ = std::fs::remove_dir_all(root);
    }
}
