use crate::auto_tune::{self as tune, Facts, Family, Measured, Pick, Record, Tier};
use crate::larp_schema::Def;
use crate::larp_settings::{self as ini, DEFAULT};
use crate::perf_check::Session;
use crate::port_settings::{Adapter, Own};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub(crate) const FILE: &str = "dvr-goal.json";
pub(crate) const CONSOLE: &str = "console";
pub(crate) const BUDGET: &str = "budget";
pub(crate) const LOOK: &str = "look";
const SERIES_S: &str = "series-s";
const SERIES_X: &str = "series-x";
const MANDY_SERIES_X_MB: f64 = 11264.0;
const CARD_HAS_ROOM: f64 = 60.0;
const FULL_HD: f64 = 1920.0 * 1080.0;
const QHD: f64 = 2560.0 * 1440.0;
const UHD: f64 = 3840.0 * 2160.0;
const MEMORY_ROOM: f64 = 0.90;
const LONG_MINUTES: f64 = 10.0;
const FEW_FRAMES: f64 = 30.0;
const TOO_FEW_FRAMES: f64 = 20.0;
const LITTLE_RAM_GB: f64 = 11.5;
const SOME_RAM_GB: f64 = 16.5;
const RECENT: usize = 5;
pub(crate) const REAL_CHANGE: f64 = 8.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Goal {
    Picture,
    #[default]
    Balanced,
    Performance,
}

pub(crate) const GOALS: [Goal; 3] = [Goal::Picture, Goal::Balanced, Goal::Performance];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Place {
    Game,
    Own,
    Dvr,
    Look,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Target {
    pub place: Place,
    pub field: String,
    pub raw: String,
}

pub(crate) struct Pc<'a> {
    pub facts: &'a Facts,
    pub defs: &'a [Def],
    pub measured: Option<&'a Measured>,
    pub hdr: Option<bool>,
    pub own: Option<&'a Own>,
    pub look_ready: bool,
    pub budget_forced: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Want {
    pub key: String,
    pub value: String,
    pub why: &'static str,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Table {
    pub wants: Vec<Want>,
    pub missing: Vec<String>,
}

fn want(key: &str, value: &str, why: &'static str) -> Want {
    Want {
        key: key.to_owned(),
        value: value.to_owned(),
        why,
    }
}

fn percent(value: &str) -> Option<f64> {
    value.strip_suffix('%')?.trim().parse().ok()
}

pub(crate) fn level(key: &str, value: &str) -> Option<f64> {
    let v = value.trim().to_ascii_lowercase();
    let unset = v.is_empty() || v == DEFAULT;
    match key {
        "resolution" if unset => Some(FULL_HD),
        "resolution" => tune::output_size(&v).map(|(w, h)| f64::from(w) * f64::from(h)),
        "upscaler_mode" if unset => Some(tune::mode_scale("quality")),
        "upscaler_mode" => (tune::MODES.contains(&v.as_str()) || v == "ultra performance")
            .then(|| tune::mode_scale(&v)),
        "texture_detail" => {
            tune::texture_level(if unset { DEFAULT } else { &v }).map(|n| -(n as f64))
        }
        CONSOLE => match v.as_str() {
            SERIES_S => Some(0.0),
            SERIES_X => Some(1.0),
            _ => None,
        },
        "crowd_density" | "traffic_density" | "draw_scale" if unset => Some(100.0),
        "crowd_density" | "traffic_density" | "draw_scale" => percent(&v),
        "texture_upgrades_a_frame" if unset => Some(5.0),
        "texture_upgrades_a_frame" => v.parse().ok(),
        "vrs_enabled" | "vol_raymarch_low" | "alpha_trans_low" | "ui_half_res"
        | "rt_fast_trace" => match v.as_str() {
            "on" => Some(0.0),
            "off" => Some(1.0),
            _ => None,
        },
        "shader_rt_profile" => ["extreme", "balanced", "stock"]
            .iter()
            .position(|p| *p == v)
            .map(|n| n as f64),
        "global_illumination_quality"
        | "reflection_quality"
        | "volumetrics_quality"
        | "directional_shadow_quality"
        | "particle_quality" => ["low", "medium", "high", "ultra"]
            .iter()
            .position(|p| *p == v)
            .map(|n| n as f64),
        _ => None,
    }
}

impl Pc<'_> {
    fn whiskey(&self) -> bool {
        self.own
            .is_some_and(|own| matches!(own.adapter, Adapter::Whiskey { .. }))
    }

    fn mandy(&self) -> bool {
        self.own
            .is_some_and(|own| matches!(own.adapter, Adapter::Mandy { .. }))
    }

    fn mandys_series_x(&self) -> bool {
        self.mandy()
            && matches!(tune::family(self.facts), Family::Rtx(_))
            && self.facts.vram_gb * 1024.0 >= MANDY_SERIES_X_MB
    }

    fn def(&self, key: &str) -> Option<&Def> {
        self.defs
            .iter()
            .find(|d| !d.launch_only && ini::current_key(&d.key) == key)
    }

    pub(crate) fn untested(&self, key: &str) -> bool {
        self.def(key).is_some_and(|d| d.untested)
    }

    pub(crate) fn target(&self, key: &str, value: &str) -> Option<Target> {
        let to = |place: Place, field: &str, raw: &str| {
            Some(Target {
                place,
                field: field.to_owned(),
                raw: raw.to_owned(),
            })
        };
        match key {
            BUDGET => return to(Place::Dvr, key, value),
            LOOK => return to(Place::Look, key, value),
            CONSOLE if self.own.is_none() => return to(Place::Dvr, key, value),
            _ => {}
        }
        if let Some(own) = self.own {
            if own.owns(key) {
                let (field, raw) = own.tuned_to(key, value)?;
                return to(Place::Own, field, &raw);
            }
            if let Some(choices) = own.field_choices(key) {
                let offered = if choices.is_empty() {
                    matches!(value, "on" | "off")
                } else {
                    choices.contains(&value)
                };
                return if offered {
                    to(Place::Own, key, value)
                } else {
                    None
                };
            }
        }
        let def = self.def(key)?;
        if value == DEFAULT || def.choices.iter().any(|c| c == value) {
            to(Place::Game, key, value)
        } else {
            None
        }
    }

    fn can(&self, key: &str, value: &str) -> bool {
        self.target(key, value).is_some()
    }

    pub(crate) fn port_named(&self, key: &str) -> bool {
        key != CONSOLE
            && self
                .own
                .is_some_and(|own| !own.owns(key) && own.field_choices(key).is_some())
    }

    fn machine(&self) -> crate::whiskey::Machine {
        use crate::system::Vendor;
        crate::whiskey::Machine {
            busy: self.measured.and_then(|m| m.busy),
            vram_gb: self.facts.vram_gb,
            ram_gb: self.facts.ram_gb,
            amd: self
                .facts
                .vendor
                .map_or_else(crate::release::amd_card, |v| v == Vendor::Amd),
            nvidia: self.facts.vendor == Some(Vendor::Nvidia),
        }
    }

    fn roomy(&self) -> bool {
        !tune::card_full(self.measured)
            && self.measured.is_none_or(|m| {
                m.collapsed.is_none() && m.vram.is_none_or(|v| v < tune::MEMORY_TIGHT)
            })
    }
}

impl Table {
    fn has(&self, key: &str) -> Option<&Want> {
        self.wants.iter().find(|w| w.key == key)
    }

    fn after(&self, key: &str, base: &dyn Fn(&str) -> String) -> String {
        self.has(key).map_or_else(|| base(key), |w| w.value.clone())
    }

    fn leave_out(&mut self, key: &str) {
        self.wants.retain(|w| w.key != key);
    }

    fn put(&mut self, pc: &Pc<'_>, next: Want) {
        if pc.can(&next.key, &next.value) {
            self.leave_out(&next.key);
            self.wants.push(next);
        }
    }

    fn lower(&mut self, pc: &Pc<'_>, base: &dyn Fn(&str) -> String, next: Want) {
        let now = level(&next.key, &self.after(&next.key, base));
        let to = level(&next.key, &next.value);
        if now.zip(to).is_some_and(|(now, to)| to < now) {
            self.put(pc, next);
        }
    }

    fn lower_or_miss(&mut self, pc: &Pc<'_>, base: &dyn Fn(&str) -> String, next: Want) {
        if pc.can(&next.key, &next.value) {
            self.lower(pc, base, next);
        } else if !self.missing.contains(&next.key) {
            self.missing.push(next.key);
        }
    }

    fn take_from(&mut self, other: &Table, key: &str) {
        self.leave_out(key);
        self.wants.extend(other.has(key).cloned());
    }
}

fn from_picks(pc: &Pc<'_>, picks: Vec<Pick>) -> Table {
    let mut table = Table::default();
    for pick in picks {
        table.put(pc, want(&pick.key, &pick.value, pick.why));
    }
    table
}

fn canonical(field: &str, raw: &str) -> (String, String) {
    const SAME: &[&str] = &[
        "upscaler",
        "upscaler_mode",
        "upscaler_sharpening",
        "texture_detail",
        "resolution",
        "frame_generation",
        "frame_generator",
    ];
    let Some(key) = SAME
        .iter()
        .find(|key| crate::whiskey::tune_field(key) == Some(field))
    else {
        return (field.to_owned(), raw.to_owned());
    };
    let value = if *key == "upscaler_mode" {
        tune::MODES
            .iter()
            .find(|mode| crate::whiskey::tuned_to(key, mode).is_some_and(|(_, r)| r == raw))
            .map_or(raw, |mode| *mode)
    } else {
        raw
    };
    ((*key).to_owned(), value.to_owned())
}

fn streets(table: &mut Table, pc: &Pc<'_>, base: &dyn Fn(&str) -> String, share: &str) {
    for key in ["crowd_density", "traffic_density"] {
        table.lower_or_miss(pc, base, want(key, share, "streets"));
    }
}

fn no_busier(table: &mut Table, base: &dyn Fn(&str) -> String) {
    table.wants.retain(|w| {
        !matches!(
            w.key.as_str(),
            "crowd_density" | "traffic_density" | "draw_scale"
        ) || level(&w.key, &w.value) <= level(&w.key, &base(&w.key))
    });
}

fn never_off(table: &mut Table) {
    table
        .wants
        .retain(|w| !(w.key == "frame_generation" && w.value.eq_ignore_ascii_case("off")));
}

fn mandys_table(picks: &mut Vec<Pick>, f: &Facts, defs: &[Def]) {
    let Some(tier) = tune::tier(f.vram_gb) else {
        return;
    };
    if tier == Tier::Gb8 {
        picks.retain(|p| p.key != "texture_detail");
        if let Some(mode) = picks.iter_mut().find(|p| p.key == "upscaler_mode") {
            mode.value = "quality".to_owned();
            mode.why = "modeQuality8";
        }
    }
    let wide = f.display.is_some_and(|(w, h)| h >= 1440 && w * 9 == h * 16);
    if tier >= Tier::Gb12
        && wide
        && tune::radeon(f)
        && defs.iter().any(|d| d.key == "resolution")
        && picks.iter().all(|p| p.key != "resolution")
    {
        picks.push(Pick {
            key: "resolution".to_owned(),
            value: "2560x1440".to_owned(),
            why: "res1440",
        });
    }
}

fn console(pc: &Pc<'_>) -> Option<Want> {
    let small = tune::series_s_measured(pc.facts, pc.measured)?;
    if small && pc.mandys_series_x() && !tune::card_full(pc.measured) {
        return Some(want(CONSOLE, SERIES_X, "consoleX"));
    }
    let why = tune::console_why_measured(pc.facts, pc.measured).unwrap_or("seriesS");
    Some(want(CONSOLE, if small { SERIES_S } else { SERIES_X }, why))
}

fn balanced(pc: &Pc<'_>, base: &dyn Fn(&str) -> String) -> Table {
    let mut picks = tune::picks(pc.facts, pc.defs, base);
    if pc.mandy() {
        mandys_table(&mut picks, pc.facts, pc.defs);
    }
    tune::settle(&mut picks, pc.facts, pc.measured, pc.defs, base);
    let mut table;
    if let Some(own) = pc.own.filter(|_| pc.whiskey()) {
        picks.retain(|pick| !own.owns(&pick.key));
        table = from_picks(pc, picks);
        for (field, raw) in crate::whiskey::recommended(&pc.machine()) {
            let (key, value) = canonical(field, raw);
            let more_already = key == "frame_generation"
                && crate::frame_causes::times(&base(&key)) > crate::frame_causes::times(&value);
            if !more_already {
                table.put(pc, want(&key, &value, "portRule"));
            }
        }
    } else {
        table = from_picks(pc, picks);
        if let Some(console) = console(pc) {
            table.put(pc, console);
        }
    }
    no_busier(&mut table, base);
    if tune::tier(pc.facts.vram_gb).is_some() {
        streets(&mut table, pc, base, "85%");
    }
    if pc.budget_forced {
        table.put(pc, want(BUDGET, "auto", "budgetAuto"));
    }
    never_off(&mut table);
    table
}

const DETAIL_12: &[(&str, &str)] = &[
    ("texture_upgrades_a_frame", "20"),
    ("global_illumination_quality", "high"),
    ("particle_quality", "ultra"),
    ("vrs_enabled", "off"),
];
const DETAIL_16: &[(&str, &str)] = &[
    ("texture_upgrades_a_frame", "40"),
    ("global_illumination_quality", "high"),
    ("reflection_quality", "high"),
    ("volumetrics_quality", "high"),
    ("directional_shadow_quality", "high"),
    ("particle_quality", "ultra"),
    ("vrs_enabled", "off"),
];
const DETAIL_RDNA4: &[(&str, &str)] = &[
    ("texture_upgrades_a_frame", "20"),
    ("global_illumination_quality", "high"),
    ("reflection_quality", "high"),
];
const DETAIL_8: &[(&str, &str)] = &[("texture_upgrades_a_frame", "10")];

fn detail(f: &Facts, tier: Tier) -> &'static [(&'static str, &'static str)] {
    match (tune::family(f), tier) {
        (Family::Rtx(_), Tier::Gb16) => DETAIL_16,
        (Family::Rtx(_), Tier::Gb12) => DETAIL_12,
        (Family::Radeon(4), Tier::Gb16) => DETAIL_RDNA4,
        (Family::Rtx(_) | Family::Radeon(_), Tier::Gb8 | Tier::Gb12 | Tier::Gb16) => DETAIL_8,
        _ => &[],
    }
}

fn picture(pc: &Pc<'_>, base: &dyn Fn(&str) -> String, balanced: &Table) -> Table {
    let f = pc.facts;
    let tier = tune::tier(f.vram_gb);
    let mut picks = tune::beauty(f, pc.defs, pc.hdr, base);
    if tier == Some(Tier::Gb8) {
        if let Some(mode) = picks.iter_mut().find(|p| p.key == "upscaler_mode") {
            mode.value = "quality".to_owned();
            mode.why = "modeQuality8";
        }
    }
    let collapsed = pc.measured.filter(|m| m.collapsed.is_some());
    tune::settle(&mut picks, f, collapsed, pc.defs, base);
    if tune::card_full(pc.measured) {
        tune::hold_load(&mut picks, base);
    }
    let look = pc
        .look_ready
        .then(|| tune::look_hint(pc.hdr, &picks, base))
        .flatten();
    let mut table = from_picks(pc, picks);
    no_busier(&mut table, base);
    if pc.whiskey() {
        for (key, value) in crate::whiskey::recommended_tuning(&pc.machine()) {
            table.put(pc, want(key, value, "portRule"));
        }
    }
    if f.threads > 8 {
        for key in ["crowd_density", "traffic_density", "draw_scale"] {
            if pc.can(key, "100%") {
                table.raise(pc, base, want(key, "100%", "fullWorld"));
            }
        }
    }
    if let (Some(tier), true) = (tier, pc.roomy()) {
        for (key, value) in detail(f, tier) {
            let why = if *key == "texture_upgrades_a_frame" {
                "sharpSooner"
            } else {
                "detail"
            };
            table.raise(pc, base, want(key, value, why));
        }
        let top = matches!(tune::family(f), Family::Rtx(_)) && f.vram_gb >= tune::TOP_VRAM_GB;
        if top {
            table.raise(
                pc,
                base,
                want("directional_shadow_quality", "ultra", "detail"),
            );
            if f.threads >= 16 {
                table.raise(pc, base, want("draw_scale", "125%", "drawFar"));
            }
        }
    }
    if let Some(console) = console(pc) {
        table.put(pc, console);
    }
    if let Some(look) = look {
        table.put(
            pc,
            want(
                LOOK,
                look,
                if look == "sharp" {
                    "lookSharp"
                } else {
                    "lookVivid"
                },
            ),
        );
    }
    if pc.budget_forced {
        table.put(pc, want(BUDGET, "auto", "budgetAuto"));
    }
    for key in ["frame_generation", "frame_generator"] {
        table.take_from(balanced, key);
    }
    let keys: Vec<String> = table
        .wants
        .iter()
        .chain(&balanced.wants)
        .map(|w| w.key.clone())
        .collect();
    for key in keys {
        let mine = level(&key, &table.after(&key, base));
        let theirs = level(&key, &balanced.after(&key, base));
        if mine.zip(theirs).is_some_and(|(mine, theirs)| mine < theirs) {
            table.take_from(balanced, &key);
        }
    }
    never_off(&mut table);
    table
}

impl Table {
    fn raise(&mut self, pc: &Pc<'_>, base: &dyn Fn(&str) -> String, next: Want) {
        if !pc.can(&next.key, &next.value) {
            if !self.missing.contains(&next.key) {
                self.missing.push(next.key);
            }
            return;
        }
        let now = level(&next.key, &self.after(&next.key, base));
        let to = level(&next.key, &next.value);
        if to.is_some_and(|to| now.is_none_or(|now| to > now)) {
            self.put(pc, next);
        }
    }
}

fn performance(pc: &Pc<'_>, base: &dyn Fn(&str) -> String, balanced: &Table) -> Table {
    let f = pc.facts;
    let mut table = balanced.clone();
    let Some(tier) = tune::tier(f.vram_gb) else {
        return table;
    };
    let raises = |table: &Table, key: &str| {
        level(key, &table.after(key, base))
            .zip(level(key, &base(key)))
            .is_some_and(|(to, now)| to > now)
    };
    if raises(&table, "resolution") {
        table.leave_out("resolution");
    }
    let room = pc
        .measured
        .is_some_and(|m| m.busy.is_some_and(|b| b <= CARD_HAS_ROOM) && m.collapsed.is_none());
    let mode = if room {
        want("upscaler_mode", "balanced", "modeRoom")
    } else {
        want("upscaler_mode", "performance", "modePerf")
    };
    table.lower(pc, base, mode);
    let output = if tier <= Tier::Gb8 {
        "1920x1080"
    } else {
        "2560x1440"
    };
    table.lower(pc, base, want("resolution", output, "resPerf"));
    let full = pc
        .measured
        .is_some_and(|m| m.vram.is_some_and(|v| v >= tune::FG_FULL_VRAM));
    let textures = match tier {
        Tier::Small | Tier::Gb6 | Tier::Gb8 => Some("2 levels down"),
        Tier::Gb12 => Some("1 level down"),
        Tier::Gb16 => full.then_some("1 level down"),
    };
    if let Some(textures) = textures {
        table.lower(pc, base, want("texture_detail", textures, "texPerf"));
    }
    table.lower(pc, base, want(CONSOLE, SERIES_S, "consoleS"));
    let few_threads = f.threads > 0 && f.threads <= 8;
    streets(
        &mut table,
        pc,
        base,
        if few_threads { "50%" } else { "65%" },
    );
    if tune::family(f) != Family::ArcB {
        table.lower_or_miss(pc, base, want("draw_scale", "80%", "drawNear"));
    }
    if pc.whiskey() {
        let nvidia = pc.machine().nvidia;
        let small = tier <= Tier::Gb8;
        let trims = [
            (
                "shader_rt_profile",
                if nvidia { "extreme" } else { "balanced" },
            ),
            ("vol_raymarch_low", "on"),
            ("alpha_trans_low", "on"),
            ("rt_fast_trace", "on"),
        ];
        for (key, value) in trims
            .into_iter()
            .chain(small.then_some(("ui_half_res", "on")))
        {
            table.lower(pc, base, want(key, value, "portRule"));
        }
    } else if matches!(tune::family(f), Family::Rtx(g) if g < 40)
        && pc.own.is_some()
        && !base("dlss_preset").eq_ignore_ascii_case("K")
    {
        table.put(pc, want("dlss_preset", "K", "presetK"));
    }
    let upscaler = table.after("upscaler", base);
    let sharpening = base("upscaler_sharpening");
    if table.has("upscaler_sharpening").is_none()
        && !upscaler.eq_ignore_ascii_case("off")
        && !upscaler.eq_ignore_ascii_case(DEFAULT)
        && (sharpening.eq_ignore_ascii_case("off") || sharpening.eq_ignore_ascii_case(DEFAULT))
    {
        table.put(pc, want("upscaler_sharpening", "0.3", "sharpen"));
    }
    never_off(&mut table);
    table
}

pub(crate) fn table(goal: Goal, pc: &Pc<'_>, base: &dyn Fn(&str) -> String) -> Table {
    let steady = balanced(pc, base);
    match goal {
        Goal::Picture => picture(pc, base, &steady),
        Goal::Balanced => steady,
        Goal::Performance => performance(pc, base, &steady),
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Wrote {
    pub key: String,
    pub place: Place,
    pub field: String,
    pub from: String,
    pub to: String,
    pub mine: bool,
    pub set: Option<String>,
}

impl Wrote {
    pub(crate) fn mark(&self) -> String {
        mark(self.place, &self.key, &self.field)
    }

    pub(crate) fn still(&self, record: &Record, now: &str) -> bool {
        let mark = self.mark();
        !record.mine.contains(&mark)
            && (now.eq_ignore_ascii_case(&self.to)
                || record
                    .set
                    .get(&mark)
                    .is_some_and(|set| set.eq_ignore_ascii_case(now)))
    }
}

pub(crate) fn mark(place: Place, key: &str, field: &str) -> String {
    match place {
        Place::Game => key.to_owned(),
        Place::Own => format!("own:{field}"),
        Place::Dvr | Place::Look => format!("dvr:{key}"),
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Files {
    pub ini: Option<String>,
    pub own: Option<String>,
    pub graphics: Value,
    pub look: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Setup {
    pub console: String,
    pub resolution: String,
    pub upscaler: String,
    pub mode: String,
    pub textures: String,
    pub generation: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Applied {
    pub goal: Goal,
    pub at: u64,
    pub wrote: Vec<Wrote>,
    pub before: Files,
    pub after: Files,
    pub was: Setup,
    pub setup: Setup,
    pub expected: Option<[f64; 2]>,
}

pub(crate) fn path(settings: &Path) -> PathBuf {
    settings.with_file_name(FILE)
}

pub(crate) fn load(settings: &Path) -> Option<Applied> {
    serde_json::from_str(&std::fs::read_to_string(path(settings)).ok()?).ok()
}

pub(crate) fn save(settings: &Path, applied: &Applied) -> std::io::Result<()> {
    let text = serde_json::to_string(applied).map_err(std::io::Error::other)?;
    tune::write_atomic(&path(settings), &text)
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Line {
    pub key: String,
    pub from: String,
    pub to: String,
    pub why: &'static str,
    pub mine: bool,
    pub port: bool,
    pub back: bool,
}

pub(crate) struct Now<'a> {
    pub record: &'a Record,
    pub last: Option<&'a Applied>,
    pub value: &'a dyn Fn(&str) -> String,
    pub own_choice: &'a dyn Fn(Place, &str, &str) -> bool,
}

impl Now<'_> {
    fn wrote(&self, key: &str) -> Option<&Wrote> {
        self.last?.wrote.iter().find(|w| w.key == key)
    }

    pub(crate) fn base(&self, key: &str) -> String {
        let now = (self.value)(key);
        match self.wrote(key) {
            Some(wrote) if wrote.still(self.record, &now) => wrote.from.clone(),
            _ => now,
        }
    }

    fn mine(&self, target: &Target, key: &str, now: &str) -> bool {
        if self
            .wrote(key)
            .is_some_and(|wrote| wrote.still(self.record, now))
        {
            return false;
        }
        let mark = mark(target.place, key, &target.field);
        let marked = |name: &str| ini::current_key(name) == mark;
        if self.record.mine.iter().any(|name| marked(name)) {
            return true;
        }
        match target.place {
            Place::Game => {
                !now.eq_ignore_ascii_case(DEFAULT)
                    && !now.is_empty()
                    && !self
                        .record
                        .set
                        .iter()
                        .any(|(name, set)| marked(name) && set.eq_ignore_ascii_case(now))
            }
            place => (self.own_choice)(place, &target.field, now),
        }
    }
}

fn same(key: &str, now: &str, to: &str) -> bool {
    const PLAIN_DEFAULT: &[&str] = &[
        "texture_detail",
        "resolution",
        "crowd_density",
        "traffic_density",
        "draw_scale",
    ];
    now.eq_ignore_ascii_case(to)
        || (now.eq_ignore_ascii_case(DEFAULT)
            && PLAIN_DEFAULT.contains(&key)
            && level(key, now) == level(key, to))
}

pub(crate) fn lines(pc: &Pc<'_>, now: &Now<'_>, table: &Table) -> Vec<Line> {
    let mut out: Vec<Line> = table
        .wants
        .iter()
        .filter_map(|w| {
            let from = (now.value)(&w.key);
            if same(&w.key, &from, &w.value) {
                return None;
            }
            let target = pc.target(&w.key, &w.value)?;
            Some(Line {
                mine: now.mine(&target, &w.key, &from),
                port: pc.port_named(&w.key),
                back: false,
                from,
                key: w.key.clone(),
                to: w.value.clone(),
                why: w.why,
            })
        })
        .collect();
    for wrote in now
        .last
        .map(|last| last.wrote.as_slice())
        .unwrap_or_default()
    {
        let from = (now.value)(&wrote.key);
        if table.has(&wrote.key).is_some()
            || !wrote.still(now.record, &from)
            || same(&wrote.key, &from, &wrote.from)
        {
            continue;
        }
        out.push(Line {
            key: wrote.key.clone(),
            from,
            to: wrote.from.clone(),
            why: "goalBack",
            mine: false,
            port: pc.port_named(&wrote.key),
            back: true,
        });
    }
    out
}

pub(crate) fn setup(after: &dyn Fn(&str) -> String) -> Setup {
    Setup {
        console: after(CONSOLE),
        resolution: after("resolution"),
        upscaler: after("upscaler"),
        mode: after("upscaler_mode"),
        textures: after("texture_detail"),
        generation: after("frame_generation"),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Weight {
    Alike,
    Lighter,
    Heavier,
    Mixed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Step {
    pub key: String,
    pub from: String,
    pub to: String,
}

pub(crate) fn weight(steps: &[Step]) -> Weight {
    let (mut up, mut down) = (false, false);
    for step in steps {
        match (level(&step.key, &step.from), level(&step.key, &step.to)) {
            (Some(from), Some(to)) => {
                up |= to > from;
                down |= to < from;
            }
            (None, Some(to)) => up |= to > 0.0,
            (Some(from), None) => down |= from > 0.0,
            (None, None) => {}
        }
    }
    match (up, down) {
        (true, true) => Weight::Mixed,
        (true, false) => Weight::Heavier,
        (false, true) => Weight::Lighter,
        (false, false) => Weight::Alike,
    }
}

const MEMORY_KEYS: &[&str] = &[CONSOLE, "resolution", "texture_detail", "upscaler_mode"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Load {
    pub all: Weight,
    pub memory: Weight,
}

pub(crate) fn load_of(steps: &[Step]) -> Load {
    let memory: Vec<Step> = steps
        .iter()
        .filter(|step| MEMORY_KEYS.contains(&step.key.as_str()))
        .cloned()
        .collect();
    Load {
        all: weight(steps),
        memory: weight(&memory),
    }
}

fn drop_key(root: &mut Map<String, Value>, place: &str) {
    let mut parts: Vec<&str> = place.split('.').collect();
    let last = parts.pop().unwrap_or(place);
    let mut node = root;
    for part in parts {
        let Some(next) = node.get_mut(part).and_then(Value::as_object_mut) else {
            return;
        };
        node = next;
    }
    node.remove(last);
}

fn put_key(root: &mut Map<String, Value>, place: &str, value: Value) {
    let mut parts: Vec<&str> = place.split('.').collect();
    let last = parts.pop().unwrap_or(place);
    let mut node = root;
    for part in parts {
        let entry = node
            .entry(part.to_owned())
            .or_insert_with(|| Value::Object(Map::new()));
        if !entry.is_object() {
            *entry = Value::Object(Map::new());
        }
        node = match entry.as_object_mut() {
            Some(next) => next,
            None => return,
        };
    }
    node.insert(last.to_owned(), value);
}

pub(crate) fn object(text: &str) -> Map<String, Value> {
    serde_json::from_str::<Value>(text.trim_start_matches('\u{feff}'))
        .ok()
        .and_then(|value| value.as_object().cloned())
        .unwrap_or_default()
}

pub(crate) fn json_back(now: &str, before: Option<&str>, places: &[&str]) -> String {
    let mut root = object(now);
    let old = Value::Object(object(before.unwrap_or_default()));
    for place in places {
        let was = place
            .split('.')
            .try_fold(&old, |node, part| node.get(part))
            .cloned();
        match was {
            Some(value) => put_key(&mut root, place, value),
            None => drop_key(&mut root, place),
        }
    }
    serde_json::to_string_pretty(&Value::Object(root)).unwrap_or_else(|_| now.to_owned())
}

pub(crate) fn ini_back(now: &str, before: Option<&str>, keys: &[&str]) -> String {
    let before = before.unwrap_or_default();
    keys.iter().fold(now.to_owned(), |text, key| {
        if ini::has(before, key) {
            ini::set(
                &text,
                key,
                &ini::current(before, key),
                ini::Section::Picture,
            )
        } else {
            ini::without(&text, key)
        }
    })
}

pub(crate) fn unwound(
    now: Option<&str>,
    before: Option<&str>,
    after: Option<&str>,
    back: impl Fn(&str) -> String,
    touched: bool,
) -> Option<String> {
    if !touched {
        return now.map(str::to_owned);
    }
    if now == after {
        return before.map(str::to_owned);
    }
    now.map(back)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Word {
    Fits,
    Edge,
    No,
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Reason {
    pub id: &'static str,
    pub word: Word,
    pub gb: Option<f64>,
    pub percent: Option<f64>,
    pub keys: Vec<String>,
}

fn reason(id: &'static str, word: Word) -> Reason {
    Reason {
        id,
        word,
        gb: None,
        percent: None,
        keys: Vec::new(),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Seen {
    Same,
    Other,
    None,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Cards {
    pub card: String,
    pub from: f64,
    pub to: f64,
    pub reports: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Players {
    pub fps: f64,
    pub count: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Bench {
    pub before: f64,
    pub after: f64,
    pub pct: f64,
    pub track: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Frames {
    pub word: Word,
    pub source: Seen,
    pub from: Option<f64>,
    pub to: Option<f64>,
    pub sessions: u32,
    pub weight: Weight,
    pub bench: Option<Bench>,
    pub cards: Option<Cards>,
    pub players: Option<Players>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Check {
    pub word: Word,
    pub reasons: Vec<Reason>,
    pub frames: Frames,
}

#[derive(Deserialize)]
struct CardRow {
    card: String,
    gb: f64,
    from: f64,
    to: f64,
    reports: u32,
}

pub(crate) fn cards_like(gpu: &str, vram_gb: f64) -> Option<Cards> {
    static ROWS: std::sync::OnceLock<Vec<CardRow>> = std::sync::OnceLock::new();
    let rows = ROWS.get_or_init(|| {
        serde_json::from_str(include_str!("../catalog/card-frames.json")).unwrap_or_default()
    });
    let model = crate::bench::gpu_model(gpu);
    let model = model.strip_suffix(" Laptop").unwrap_or(&model);
    let found = rows
        .iter()
        .find(|r| r.card.eq_ignore_ascii_case(model) && (r.gb - vram_gb).abs() < 1.0)?;
    Some(Cards {
        card: found.card.clone(),
        from: found.from,
        to: found.to,
        reports: found.reports,
    })
}

fn generation(value: &str) -> Option<u32> {
    match value.trim().to_ascii_lowercase().as_str() {
        "" | DEFAULT => None,
        other => Some(crate::frame_causes::times(other)),
    }
}

#[derive(Clone, Copy, PartialEq)]
struct Shape {
    textures: Option<f64>,
    mode: Option<f64>,
    generation: Option<u32>,
}

fn shape_of(setup: &Setup) -> Shape {
    Shape {
        textures: level("texture_detail", &setup.textures),
        mode: Some(setup.mode.as_str())
            .filter(|m| !m.is_empty() && !m.eq_ignore_ascii_case(DEFAULT))
            .and_then(|m| level("upscaler_mode", m)),
        generation: generation(&setup.generation),
    }
}

fn shape_played(s: &Session) -> Option<Shape> {
    let f = &s.frames.as_ref()?.facts;
    Some(Shape {
        textures: Some(f.textures.as_str())
            .filter(|t| !t.is_empty())
            .and_then(|t| level("texture_detail", t)),
        mode: Some(f.mode.as_str())
            .filter(|m| !m.is_empty() && !m.eq_ignore_ascii_case(DEFAULT))
            .and_then(|m| level("upscaler_mode", m)),
        generation: Some(f.generation.max(1)),
    })
}

fn near(a: Option<f64>, b: Option<f64>) -> bool {
    a.zip(b).is_some_and(|(a, b)| (a - b).abs() < 0.001)
}

fn played_like(played: Shape, setup: Shape) -> bool {
    near(played.textures, setup.textures)
        && near(played.mode, setup.mode)
        && setup
            .generation
            .is_none_or(|g| played.generation == Some(g))
}

fn at_most(played: Shape, setup: Shape) -> bool {
    let under = |a: Option<f64>, b: Option<f64>| a.zip(b).is_some_and(|(a, b)| a <= b + 0.001);
    under(played.textures, setup.textures)
        && under(played.mode, setup.mode)
        && played.generation.unwrap_or(1) <= setup.generation.unwrap_or(1)
}

fn counted(s: &Session) -> bool {
    s.counts && s.test.is_none() && s.stats.is_some()
}

fn medians(sessions: &[&Session]) -> Vec<f64> {
    sessions
        .iter()
        .filter_map(|s| s.stats.as_ref().map(|s| s.median))
        .collect()
}

fn middle(values: &[f64]) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let n = sorted.len();
    Some(if n % 2 == 1 {
        sorted[n / 2]
    } else {
        (sorted[n / 2 - 1] + sorted[n / 2]) / 2.0
    })
}

fn newest<'a>(sessions: &[&'a Session], version: Option<&str>) -> (Vec<&'a Session>, bool) {
    let mut kept: Vec<&Session> = sessions
        .iter()
        .copied()
        .filter(|s| version.is_none() || s.version.as_deref() == version)
        .collect();
    let other_version = kept.is_empty() && !sessions.is_empty();
    if other_version {
        kept = sessions.to_vec();
    }
    kept.sort_by_key(|s| s.at);
    let from = kept.len().saturating_sub(RECENT);
    (kept.split_off(from), other_version)
}

pub(crate) struct Proof<'a> {
    pub sessions: &'a [Session],
    pub since: Option<u64>,
    pub version: Option<&'a str>,
    pub bench: Option<Bench>,
    pub cards: Option<Cards>,
    pub players: Option<Players>,
}

fn card_reasons(pc: &Pc<'_>, setup: &Setup, memory: Weight, sessions: &[&Session]) -> Vec<Reason> {
    let f = pc.facts;
    let Some(tier) = tune::tier(f.vram_gb) else {
        return vec![reason("cardUnknown", Word::Unknown)];
    };
    let mut out = Vec::new();
    let mut say = |id: &'static str, word: Word| {
        out.push(Reason {
            gb: Some(f.vram_gb.round()),
            ..reason(id, word)
        });
    };
    if setup.console == SERIES_X {
        if tune::radeon(f) {
            say("radeonX", Word::Edge);
        } else if tier <= Tier::Gb8 {
            say("consoleX", Word::No);
        } else if tier == Tier::Gb12 && !pc.mandys_series_x() {
            say("consoleX", Word::Edge);
        }
    }
    let output = level("resolution", &setup.resolution).unwrap_or(FULL_HD);
    if output >= UHD && tier <= Tier::Gb12 {
        say(
            "output4k",
            if tier <= Tier::Gb8 {
                Word::No
            } else {
                Word::Edge
            },
        );
    } else if output >= QHD && tier <= Tier::Gb8 {
        say("output1440", Word::Edge);
    }
    let textures = level("texture_detail", &setup.textures).unwrap_or(0.0);
    if (textures > -0.5 && tier <= Tier::Gb8 && !(pc.mandy() && tier == Tier::Gb8))
        || (textures > -1.5 && tier <= Tier::Gb6)
    {
        say("textures", Word::Edge);
    }
    let seen = memory_seen(setup, memory, sessions, pc.measured.and_then(|m| m.vram));
    if out.is_empty() && seen.as_ref().is_none_or(|r| r.word == Word::Fits) {
        out.push(Reason {
            gb: Some(f.vram_gb.round()),
            ..reason("cardFits", Word::Fits)
        });
    }
    out.extend(seen);
    out
}

fn memory_seen(
    setup: &Setup,
    weight: Weight,
    sessions: &[&Session],
    measured: Option<f64>,
) -> Option<Reason> {
    let wanted = shape_of(setup);
    let seen: Vec<(Shape, f64, f64)> = sessions
        .iter()
        .filter_map(|s| {
            let facts = &s.frames.as_ref()?.facts;
            Some((
                shape_played(s)?,
                facts.memory?,
                facts.minutes.unwrap_or(0.0),
            ))
        })
        .collect();
    let most = |found: &dyn Fn(&(Shape, f64, f64)) -> bool| {
        seen.iter()
            .filter(|row| found(row))
            .map(|row| row.1)
            .max_by(f64::total_cmp)
    };
    let full = most(&|(shape, memory, _)| *memory >= tune::MEMORY_FULL && at_most(*shape, wanted));
    let said = |id: &'static str, word: Word, share: f64| {
        Some(Reason {
            percent: Some(share),
            ..reason(id, word)
        })
    };
    if let Some(share) = full {
        return said("cardFull", Word::Edge, share);
    }
    let room = most(&|(shape, memory, minutes)| {
        *minutes >= LONG_MINUTES && *memory <= MEMORY_ROOM && at_most(wanted, *shape)
    });
    if let Some(share) = room {
        return said("cardRoom", Word::Fits, share);
    }
    let last = seen
        .last()
        .map(|row| row.1)
        .or(measured)
        .filter(|share| *share >= tune::MEMORY_FULL)?;
    if weight == Weight::Lighter {
        said("cardLighter", Word::Fits, last)
    } else {
        said("cardFull", Word::Edge, last)
    }
}

fn ram_reason(f: &Facts) -> Option<Reason> {
    let (id, word) = if f.ram_gb <= 0.0 {
        return None;
    } else if f.ram_gb < LITTLE_RAM_GB {
        ("ramLow", Word::Edge)
    } else if f.ram_gb <= SOME_RAM_GB {
        ("ramTight", Word::Fits)
    } else {
        ("ramFits", Word::Fits)
    };
    Some(Reason {
        gb: Some(f.ram_gb.round()),
        ..reason(id, word)
    })
}

fn frames(setup: &Setup, weight: Weight, proof: Proof<'_>, sessions: &[&Session]) -> Frames {
    let wanted = shape_of(setup);
    let alike: Vec<&Session> = sessions
        .iter()
        .copied()
        .filter(|s| weight == Weight::Alike && proof.since.is_none_or(|at| s.at >= at))
        .filter(|s| shape_played(s).is_some_and(|played| played_like(played, wanted)))
        .collect();
    let (source, used) = if !alike.is_empty() {
        (Seen::Same, newest(&alike, None).0)
    } else if !sessions.is_empty() {
        (Seen::Other, newest(sessions, None).0)
    } else {
        (Seen::None, Vec::new())
    };
    let fps = medians(&used);
    let centre = middle(&fps);
    let few = |fps: f64| {
        if fps < TOO_FEW_FRAMES {
            Word::No
        } else if fps < FEW_FRAMES {
            Word::Edge
        } else {
            Word::Fits
        }
    };
    let word = match (source, centre) {
        (Seen::Same, Some(fps)) => few(fps),
        (Seen::Other, Some(fps)) if weight != Weight::Lighter => few(fps).min(Word::Edge),
        (Seen::None, _) => match &proof.cards {
            Some(cards) if cards.to < TOO_FEW_FRAMES => Word::Edge,
            _ => Word::Fits,
        },
        _ => Word::Fits,
    };
    Frames {
        word,
        source,
        from: fps.iter().copied().min_by(f64::total_cmp),
        to: fps.iter().copied().max_by(f64::total_cmp),
        sessions: fps.len() as u32,
        weight,
        bench: proof.bench,
        cards: proof.cards,
        players: proof.players,
    }
}

pub(crate) fn check(
    pc: &Pc<'_>,
    setup: &Setup,
    load: Load,
    missing: &[String],
    proof: Proof<'_>,
) -> Check {
    let played: Vec<&Session> = proof.sessions.iter().filter(|s| counted(s)).collect();
    let here: Vec<&Session> = played
        .iter()
        .copied()
        .filter(|s| proof.version.is_none() || s.version.as_deref() == proof.version)
        .collect();
    let played = if here.is_empty() { played } else { here };
    let mut reasons = card_reasons(pc, setup, load.memory, &played);
    reasons.extend(ram_reason(pc.facts));
    let port = if missing.is_empty() {
        "portFits"
    } else {
        "portMissing"
    };
    reasons.push(Reason {
        keys: missing.to_vec(),
        ..reason(port, Word::Fits)
    });
    let frames = frames(setup, load.all, proof, &played);
    let word = reasons
        .iter()
        .map(|r| r.word)
        .chain([frames.word])
        .max()
        .unwrap_or(Word::Unknown);
    reasons.sort_by_key(|r| std::cmp::Reverse(r.word));
    Check {
        word,
        reasons,
        frames,
    }
}

const TRACK_KEYS: &[&str] = &[
    "profile",
    "resolution",
    "upscaler",
    "upscaler_mode",
    "texture_detail",
];

fn track_values(setup: &Setup) -> BTreeMap<&'static str, String> {
    TRACK_KEYS
        .iter()
        .map(|key| {
            let value = match *key {
                "profile" => &setup.console,
                "resolution" => &setup.resolution,
                "upscaler" => &setup.upscaler,
                "upscaler_mode" => &setup.mode,
                _ => &setup.textures,
            };
            (*key, value.to_ascii_lowercase())
        })
        .collect()
}

pub(crate) fn bench_change(
    runs: &[crate::virage::Entry],
    was: &Setup,
    setup: &Setup,
) -> Option<Bench> {
    let (before, after) = (track_values(was), track_values(setup));
    if before == after {
        return None;
    }
    let done: Vec<(&crate::virage::Record, f64)> = runs
        .iter()
        .filter(|run| run.record.status == "complete" && !run.record.warmup)
        .filter_map(|run| Some((&run.record, run.numbers?.fps)))
        .collect();
    let is = |record: &crate::virage::Record, values: &BTreeMap<&'static str, String>| {
        values.iter().all(|(key, value)| {
            record
                .settings
                .get(*key)
                .is_some_and(|v| v.eq_ignore_ascii_case(value))
        })
    };
    let newest = done
        .iter()
        .filter(|(record, _)| is(record, &after))
        .max_by_key(|(record, _)| record.started)?
        .0;
    let on_track = |values: &BTreeMap<&'static str, String>| {
        let fps: Vec<f64> = done
            .iter()
            .filter(|(record, _)| {
                record.track == newest.track && record.port == newest.port && is(record, values)
            })
            .map(|(_, fps)| *fps)
            .collect();
        middle(&fps)
    };
    let (from, to) = (on_track(&before)?, on_track(&after)?);
    Some(Bench {
        before: crate::perf_check::tenth(from),
        after: crate::perf_check::tenth(to),
        pct: crate::perf_check::tenth((to - from) / from * 100.0),
        track: newest.track.clone(),
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Kind {
    Waiting,
    Short,
    Changed,
    First,
    Yes,
    Even,
    No,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Next {
    Undo,
    Balanced,
    Performance,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Outcome {
    pub kind: Kind,
    pub goal: Goal,
    pub at: u64,
    pub session: Option<u64>,
    pub sessions: u32,
    pub fps: Option<f64>,
    pub base: Option<f64>,
    pub pct: Option<f64>,
    pub low: Option<[f64; 2]>,
    pub memory: Option<[f64; 2]>,
    pub expected: Option<[f64; 2]>,
    pub updated: bool,
    pub moved: bool,
    pub bench: Option<Bench>,
    pub next: Vec<Next>,
}

fn pair(
    before: &[&Session],
    after: &[&Session],
    of: impl Fn(&crate::frame_causes::Facts) -> Option<f64>,
) -> Option<[f64; 2]> {
    let values = |sessions: &[&Session]| -> Vec<f64> {
        sessions
            .iter()
            .filter_map(|s| of(&s.frames.as_ref()?.facts))
            .collect()
    };
    Some([middle(&values(before))?, middle(&values(after))?])
}

fn verdict(goal: Goal, pct: f64, eased: bool) -> Kind {
    let helped = match goal {
        Goal::Picture => true,
        Goal::Balanced => pct >= REAL_CHANGE,
        Goal::Performance => pct >= REAL_CHANGE || eased,
    };
    if pct <= -REAL_CHANGE {
        Kind::No
    } else if helped {
        Kind::Yes
    } else {
        Kind::Even
    }
}

fn next(kind: Kind, goal: Goal) -> Vec<Next> {
    match (kind, goal) {
        (Kind::No, Goal::Picture) | (Kind::Even, Goal::Performance) => {
            vec![Next::Undo, Next::Balanced]
        }
        (Kind::No, Goal::Balanced) => vec![Next::Undo, Next::Performance],
        (Kind::No, Goal::Performance) | (Kind::Changed, _) => vec![Next::Undo],
        _ => Vec::new(),
    }
}

pub(crate) fn outcome(
    applied: &Applied,
    sessions: &[Session],
    runs: &[crate::virage::Entry],
) -> Outcome {
    let since: Vec<&Session> = sessions
        .iter()
        .filter(|s| s.at >= applied.at && s.test.is_none())
        .collect();
    let bench = bench_change(runs, &applied.was, &applied.setup);
    let mut out = Outcome {
        kind: Kind::Waiting,
        goal: applied.goal,
        at: applied.at,
        session: since.last().map(|s| s.at),
        sessions: 0,
        fps: None,
        base: None,
        pct: None,
        low: None,
        memory: None,
        expected: applied.expected,
        updated: false,
        moved: false,
        bench,
        next: Vec::new(),
    };
    let played = !since.is_empty();
    let long: Vec<&Session> = since.into_iter().filter(|s| counted(s)).collect();
    if long.is_empty() {
        out.kind = match &out.bench {
            Some(bench) => verdict(applied.goal, bench.pct, false),
            None if played => Kind::Short,
            None => Kind::Waiting,
        };
        out.next = next(out.kind, applied.goal);
        return out;
    }
    let wanted = shape_of(&applied.setup);
    let fits: Vec<&Session> = long
        .into_iter()
        .filter(|s| {
            shape_played(s).is_none_or(|played| {
                near(played.textures, wanted.textures)
                    && (played.mode.is_none()
                        || wanted.mode.is_none()
                        || near(played.mode, wanted.mode))
                    && wanted
                        .generation
                        .is_none_or(|g| played.generation == Some(g))
            })
        })
        .collect();
    if fits.is_empty() {
        out.kind = Kind::Changed;
        out.next = next(out.kind, applied.goal);
        return out;
    }
    let (after, _) = newest(&fits, None);
    let version = after.last().and_then(|s| s.version.clone());
    let earlier: Vec<&Session> = sessions
        .iter()
        .filter(|s| s.at < applied.at && counted(s))
        .collect();
    let (before, updated) = newest(&earlier, version.as_deref());
    let fps = middle(&medians(&after)).unwrap_or_default();
    out.sessions = after.len() as u32;
    out.session = after.last().map(|s| s.at);
    out.fps = Some(crate::perf_check::tenth(fps));
    out.moved = after.iter().any(|s| s.settings_moved);
    let Some(base) = middle(&medians(&before)).filter(|base| *base > 0.0) else {
        out.kind = Kind::First;
        return out;
    };
    let pct = (fps - base) / base * 100.0;
    out.base = Some(crate::perf_check::tenth(base));
    out.pct = Some(crate::perf_check::tenth(pct));
    out.updated = updated;
    out.low = pair(&before, &after, |f| {
        f.low.filter(|low| f.fps.is_none_or(|fps| *low <= fps))
    });
    out.memory = pair(&before, &after, |f| f.memory);
    let freed = out
        .memory
        .is_some_and(|[was, now]| was >= tune::MEMORY_FULL && now <= tune::FG_FULL_VRAM);
    let steadier = out
        .low
        .is_some_and(|[was, now]| was > 0.0 && (now - was) / was * 100.0 >= REAL_CHANGE * 2.0);
    out.kind = verdict(applied.goal, pct, freed || steadier);
    out.next = next(out.kind, applied.goal);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::Vendor;
    use std::collections::BTreeSet;

    const CARDS: &[(&str, Vendor, f64)] = &[
        ("NVIDIA GeForce RTX 5050", Vendor::Nvidia, 8.0),
        ("NVIDIA GeForce RTX 4060", Vendor::Nvidia, 8.0),
        ("NVIDIA GeForce RTX 3060", Vendor::Nvidia, 12.0),
        ("NVIDIA GeForce RTX 4070", Vendor::Nvidia, 12.0),
        ("NVIDIA GeForce RTX 4090", Vendor::Nvidia, 24.0),
        ("AMD Radeon RX 6700 XT", Vendor::Amd, 12.0),
        ("AMD Radeon RX 9070", Vendor::Amd, 16.0),
        ("Intel(R) Arc(TM) B580 Graphics", Vendor::Intel, 12.0),
        ("NVIDIA GeForce RTX 2060", Vendor::Nvidia, 6.0),
        ("NVIDIA GeForce RTX 5080", Vendor::Nvidia, 16.0),
        ("AMD Radeon RX 6600", Vendor::Amd, 8.0),
        ("NVIDIA GeForce GTX 1660 SUPER", Vendor::Nvidia, 6.0),
    ];

    const ASKED: usize = 8;

    const SOURCES: &[(&str, &str)] = &[
        (
            "modeQuality8",
            "Mandy recommended-settings.md: 8 GB, upscaler_mode quality; larp#6071: Balanced to Performance changed nothing on an RTX 4060",
        ),
        (
            "modePerf",
            "vodka graphics-presets.ts Performance; larp#6616: RTX 4080 1440p quality 37.7, balanced 43.3 fps",
        ),
        (
            "modeRoom",
            "DVR's own measure of the last session: card 60% busy or less",
        ),
        (
            "resPerf",
            "larp#5200 and #6254: 1440p on 8 GB; larp#6172: 4K 3-7 fps against 33-40 at 1440p",
        ),
        (
            "texPerf",
            "vodka graphics-presets.ts Performance 1 level down; Mandy settings: a level frees three quarters of the nearest textures' memory",
        ),
        (
            "consoleS",
            "vodka graphics-presets.ts Performance Series S; larp#3158: Series S 25-32, Series X 22-27 fps",
        ),
        (
            "consoleX",
            "Mandy recommended-settings.md: series-x from 11264 MB; gamegpu RTX 5070 12 GB Series X 28-36 fps",
        ),
        (
            "streets",
            "vodka graphics-presets.ts Performance crowd 65%; larp#5271 and #4889: 25 fps at 4-6k draws, 16 at 10-12k",
        ),
        (
            "fullWorld",
            "vodka graphics-presets.ts Balanced and Quality: full streets, draw 100% and more",
        ),
        ("drawNear", "vodka graphics-presets.ts Performance draw 80%"),
        ("drawFar", "vodka graphics-presets.ts Quality draw 125%"),
        (
            "detail",
            "vodka#1999: RTX 5080, 13 runs; tequila RECOMMENDED_CONFIG particles ultra, VRS off",
        ),
        (
            "sharpSooner",
            "larp faq 16: 40 upgrades a frame, sharp after 20 seconds instead of 35 to 45",
        ),
        (
            "presetK",
            "larp#6611: K 31.8 against M 27.6 fps on an RTX 3080; NVIDIA advises K on RTX 20 and 30",
        ),
        ("goalBack", "the value before DVR's own last goal"),
        (
            "budgetAuto",
            "larp: the automatic stream budget under 10 GB",
        ),
        (
            "portRule",
            "Whiskey's own recommended table, whiskey.rs recommended",
        ),
        ("lookSharp", "DVR's ReShade looks: sharp up to 1080p"),
        ("lookVivid", "DVR's ReShade looks: vivid above 1080p"),
    ];

    fn def(key: &str, untested: bool, choices: &[&str]) -> Def {
        Def {
            key: key.into(),
            untested,
            label: String::new(),
            about: String::new(),
            choices: choices.iter().map(|c| (*c).to_owned()).collect(),
            env: None,
            launch_only: false,
        }
    }

    fn vodka_defs() -> Vec<Def> {
        const SHARES: &[&str] = &["40%", "50%", "65%", "75%", "85%", "100%", "125%"];
        let mut defs = ini::static_defs();
        defs.push(def("crowd_density", false, SHARES));
        defs.push(def("traffic_density", false, SHARES));
        defs.push(def(
            "draw_scale",
            false,
            &["60%", "70%", "80%", "90%", "100%", "125%", "150%"],
        ));
        defs.push(def("hdr", false, &["off", "on"]));
        defs
    }

    fn nowhere(name: &str) -> PathBuf {
        std::env::temp_dir()
            .join("dvr-goals-nothing-here")
            .join(name)
    }

    fn ports() -> Vec<(&'static str, Vec<Def>, Option<Own>)> {
        let app = nowhere("app");
        let own = |adapter: Adapter, file: &str| {
            Some(Own {
                adapter,
                path: nowhere(file),
            })
        };
        vec![
            ("LarpCity", ini::static_defs(), None),
            (
                "Vodka",
                vodka_defs(),
                own(
                    Adapter::Vodka {
                        app: app.clone(),
                        tequila: false,
                    },
                    "vodka.json",
                ),
            ),
            (
                "Tequila",
                vodka_defs(),
                own(
                    Adapter::Vodka {
                        app: app.clone(),
                        tequila: true,
                    },
                    "tequila.json",
                ),
            ),
            (
                "Mandy",
                crate::larp_schema::mandy().to_vec(),
                own(Adapter::Mandy { app: app.clone() }, "mandy.json"),
            ),
            (
                "Whiskey",
                vodka_defs(),
                own(Adapter::Whiskey { root: app }, "whiskey.json"),
            ),
        ]
    }

    fn facts(gpu: &str, vendor: Vendor, vram_gb: f64) -> Facts {
        Facts {
            vendor: Some(vendor),
            gpu: gpu.into(),
            vram_gb,
            threads: 16,
            ram_gb: 32.0,
            hags_on: Some(true),
            display: Some((2560, 1440)),
            hz: Some(144),
            ..Facts::default()
        }
    }

    fn pc<'a>(facts: &'a Facts, defs: &'a [Def], own: Option<&'a Own>) -> Pc<'a> {
        Pc {
            facts,
            defs,
            measured: None,
            hdr: None,
            own,
            look_ready: false,
            budget_forced: false,
        }
    }

    fn base_of(own: Option<&Own>, set: &[(&str, &str)], key: &str) -> String {
        if let Some((_, value)) = set.iter().find(|(k, _)| *k == key) {
            return (*value).to_owned();
        }
        if key == CONSOLE {
            return SERIES_S.to_owned();
        }
        own.and_then(|own| {
            own.tune_value(key).or_else(|| {
                let field = if own.owns(key) {
                    crate::whiskey::tune_field(key).filter(|_| own.follows_own_table())?
                } else {
                    key
                };
                own.value(field)
            })
        })
        .unwrap_or_else(|| DEFAULT.to_owned())
    }

    type Kept = std::cell::RefCell<BTreeMap<String, String>>;

    fn kept_base(own: Option<&Own>, set: &[(&str, &str)], key: &str, kept: &Kept) -> String {
        if let Some((_, value)) = set.iter().find(|(k, _)| *k == key) {
            return (*value).to_owned();
        }
        if let Some(value) = kept.borrow().get(key) {
            return value.clone();
        }
        let value = base_of(own, &[], key);
        kept.borrow_mut().insert(key.to_owned(), value.clone());
        value
    }

    fn measures() -> Vec<Option<Measured>> {
        let m = |fps, low, vram, busy, collapsed| {
            Some(Measured {
                fps,
                low: Some(low),
                vram: Some(vram),
                busy: Some(busy),
                minutes: 30.0,
                collapsed,
                stepped: false,
            })
        };
        vec![
            None,
            m(34.0, 27.0, 0.6, 55.0, None),
            m(22.5, 18.0, 1.01, 100.0, None),
            m(22.0, 13.0, 1.04, 70.0, None),
            m(20.0, 9.0, 0.99, 90.0, Some(18.0)),
        ]
    }

    const STATES: &[&[(&str, &str)]] = &[
        &[],
        &[("resolution", "3840x2160"), ("upscaler_mode", "native")],
        &[("upscaler_mode", "ultra performance")],
        &[("frame_generation", "2x"), ("texture_detail", "full")],
        &[
            ("frame_generation", "4x"),
            ("texture_detail", "2 levels down"),
        ],
        &[
            ("console", "series-x"),
            ("crowd_density", "40%"),
            ("global_illumination_quality", "ultra"),
        ],
    ];

    const HEAVY: &[&str] = &[
        "resolution",
        "upscaler_mode",
        "texture_detail",
        "console",
        "crowd_density",
        "traffic_density",
        "draw_scale",
        "texture_upgrades_a_frame",
        "vrs_enabled",
        "global_illumination_quality",
        "reflection_quality",
        "volumetrics_quality",
        "directional_shadow_quality",
        "particle_quality",
        "shader_rt_profile",
        "vol_raymarch_low",
        "alpha_trans_low",
        "rt_fast_trace",
        "ui_half_res",
    ];

    #[test]
    fn the_picture_is_never_lighter_and_the_frames_never_heavier_than_balanced() {
        let mut looked = 0;
        for (port, defs, own) in ports() {
            let kept = Kept::default();
            for &(gpu, vendor, gb) in CARDS {
                for display in [(1920, 1080), (2560, 1440), (3840, 2160)] {
                    for threads in [8, 20] {
                        for measured in measures() {
                            for state in STATES {
                                let mut f = facts(gpu, vendor, gb);
                                f.display = Some(display);
                                f.threads = threads;
                                let pc = Pc {
                                    measured: measured.as_ref(),
                                    ..pc(&f, &defs, own.as_ref())
                                };
                                let base = |key: &str| kept_base(own.as_ref(), state, key, &kept);
                                let tables = GOALS.map(|goal| table(goal, &pc, &base));
                                let told = format!(
                                    "{port} {gpu} {display:?} {threads} {state:?} {measured:?}"
                                );
                                for key in HEAVY {
                                    let load = |t: &Table| level(key, &t.after(key, &base));
                                    let [picture, balanced, frames] =
                                        [load(&tables[0]), load(&tables[1]), load(&tables[2])];
                                    if let Some((a, b)) = picture.zip(balanced) {
                                        assert!(a >= b, "{told}: {key} {a} < {b}");
                                    }
                                    if let Some((a, b)) = balanced.zip(frames) {
                                        assert!(a >= b, "{told}: {key} {a} < {b}");
                                    }
                                }
                                let generated = tables
                                    .each_ref()
                                    .map(|t| t.after("frame_generation", &base));
                                assert!(
                                    generated.iter().all(|g| *g == generated[0]),
                                    "{told}: {generated:?}"
                                );
                                for t in &tables {
                                    for w in &t.wants {
                                        assert!(
                                            !(w.key.starts_with("frame_gen") && w.value == "off"),
                                            "{told}: {w:?}"
                                        );
                                        assert!(pc.can(&w.key, &w.value), "{told}: {w:?}");
                                        assert_ne!(w.value, "ultra performance", "{told}");
                                    }
                                    let keys: BTreeSet<&str> =
                                        t.wants.iter().map(|w| w.key.as_str()).collect();
                                    assert_eq!(keys.len(), t.wants.len(), "{told}: {t:?}");
                                }
                                looked += 1;
                            }
                        }
                    }
                }
            }
        }
        assert!(looked > 5000, "{looked}");
    }

    fn result(t: &Table, base: &dyn Fn(&str) -> String) -> Vec<String> {
        HEAVY
            .iter()
            .chain(&["upscaler_sharpening"])
            .map(|key| t.after(key, base))
            .collect()
    }

    #[test]
    fn each_card_gets_three_different_answers() {
        for (port, defs, own) in ports() {
            for &(gpu, vendor, gb) in &CARDS[..ASKED] {
                let f = facts(gpu, vendor, gb);
                let pc = pc(&f, &defs, own.as_ref());
                let base = |key: &str| base_of(own.as_ref(), &[], key);
                let got = GOALS.map(|goal| result(&table(goal, &pc, &base), &base));
                assert_ne!(got[0], got[1], "{port} {gpu}: picture and balanced");
                assert_ne!(got[1], got[2], "{port} {gpu}: balanced and performance");
            }
        }
    }

    fn answer(gpu: &str, vendor: Vendor, gb: f64, goal: Goal, keys: &[&str]) -> Vec<String> {
        let f = facts(gpu, vendor, gb);
        let (_, defs, own) = ports().remove(1);
        let pc = pc(&f, &defs, own.as_ref());
        let base = |key: &str| base_of(own.as_ref(), &[], key);
        let t = table(goal, &pc, &base);
        keys.iter().map(|key| t.after(key, &base)).collect()
    }

    #[test]
    fn the_table_of_real_cards_in_vodka() {
        let keys = [
            "resolution",
            "upscaler_mode",
            "texture_detail",
            "console",
            "crowd_density",
            "frame_generation",
        ];
        let told = |gpu, vendor, gb, goal| answer(gpu, vendor, gb, goal, &keys).join(" | ");
        let small = ("NVIDIA GeForce RTX 5050", Vendor::Nvidia, 8.0);
        assert_eq!(
            GOALS.map(|goal| told(small.0, small.1, small.2, goal)),
            [
                "default | quality | 1 level down | series-s | default | default",
                "default | balanced | 1 level down | series-s | 85% | default",
                "default | performance | 2 levels down | series-s | 65% | default",
            ]
        );
        assert_eq!(
            GOALS.map(|goal| told("NVIDIA GeForce RTX 4070", Vendor::Nvidia, 12.0, goal)),
            [
                "2560x1440 | quality | default | series-s | default | 2x",
                "2560x1440 | quality | default | series-s | 85% | 2x",
                "default | performance | 1 level down | series-s | 65% | 2x",
            ]
        );
        assert_eq!(
            GOALS.map(|goal| told("NVIDIA GeForce RTX 4090", Vendor::Nvidia, 24.0, goal)),
            [
                "2560x1440 | native | default | series-x | default | 2x",
                "2560x1440 | quality | default | series-x | 85% | 2x",
                "default | performance | default | series-s | 65% | 2x",
            ]
        );
        assert_eq!(
            GOALS.map(|goal| told("AMD Radeon RX 9070", Vendor::Amd, 16.0, goal)),
            [
                "2560x1440 | quality | default | series-s | default | default",
                "2560x1440 | quality | default | series-s | 85% | default",
                "default | performance | default | series-s | 65% | default",
            ]
        );
        assert_eq!(
            answer(
                "NVIDIA GeForce RTX 3060",
                Vendor::Nvidia,
                12.0,
                Goal::Performance,
                &["dlss_preset", "draw_scale"]
            ),
            ["K", "80%"]
        );
        assert_eq!(
            answer(
                "Intel(R) Arc(TM) B580 Graphics",
                Vendor::Intel,
                12.0,
                Goal::Performance,
                &["upscaler", "draw_scale"]
            ),
            ["fsr", "default"],
            "aggressive draw distances reset Arc drivers"
        );
        assert_eq!(
            answer(
                "NVIDIA GeForce RTX 5080",
                Vendor::Nvidia,
                16.0,
                Goal::Picture,
                &[
                    "global_illumination_quality",
                    "particle_quality",
                    "draw_scale"
                ]
            ),
            ["high", "ultra", "default"]
        );
    }

    #[test]
    fn the_best_picture_gives_back_what_was_lowered_even_after_a_full_card() {
        let f = facts("NVIDIA GeForce RTX 5050", Vendor::Nvidia, 8.0);
        let (_, defs, own) = ports().remove(1);
        let full = Measured {
            fps: 23.6,
            low: Some(13.2),
            vram: Some(1.04),
            minutes: 106.0,
            ..Measured::default()
        };
        let pc = Pc {
            measured: Some(&full),
            ..pc(&f, &defs, own.as_ref())
        };
        let state = [
            ("upscaler_mode", "balanced"),
            ("texture_detail", "2 levels down"),
            ("crowd_density", "40%"),
            ("traffic_density", "40%"),
            ("draw_scale", "60%"),
        ];
        let base = |key: &str| base_of(own.as_ref(), &state, key);
        let after = |goal: Goal| {
            let table = table(goal, &pc, &base);
            state.map(|(key, _)| table.after(key, &base))
        };
        assert_eq!(
            after(Goal::Picture),
            ["quality", "1 level down", "100%", "100%", "100%"]
        );
        assert_eq!(after(Goal::Performance)[1..], state.map(|(_, v)| v)[1..]);
        assert_eq!(after(Goal::Performance)[0], "performance");
    }

    #[test]
    fn balanced_follows_mandys_own_table() {
        let f = facts("NVIDIA GeForce RTX 4070", Vendor::Nvidia, 12.0);
        let (_, defs, own) = ports().remove(3);
        let mandy = pc(&f, &defs, own.as_ref());
        let base = |key: &str| base_of(own.as_ref(), &[], key);
        let console = GOALS.map(|goal| table(goal, &mandy, &base).after(CONSOLE, &base));
        assert_eq!(console, [SERIES_X, SERIES_X, SERIES_S]);
        assert_eq!(
            table(Goal::Performance, &mandy, &base).missing,
            ["draw_scale"]
        );
        let full = Measured {
            busy: Some(95.0),
            ..Measured::default()
        };
        let busy = Pc {
            measured: Some(&full),
            ..pc(&f, &defs, own.as_ref())
        };
        for goal in GOALS {
            assert_eq!(table(goal, &busy, &base).after(CONSOLE, &base), SERIES_S);
        }
        let mode_and_textures = |f: &Facts| {
            let mandy = pc(f, &defs, own.as_ref());
            GOALS.map(|goal| {
                let t = table(goal, &mandy, &base);
                [
                    t.after("upscaler_mode", &base),
                    t.after("texture_detail", &base),
                ]
            })
        };
        assert_eq!(
            mode_and_textures(&facts("NVIDIA GeForce RTX 5050", Vendor::Nvidia, 8.0)),
            [
                ["quality", "default"],
                ["quality", "default"],
                ["performance", "2 levels down"],
            ]
        );
        assert_eq!(
            mode_and_textures(&facts("NVIDIA GeForce RTX 2060", Vendor::Nvidia, 6.0))[1],
            ["default", "2 levels down"]
        );
        let radeon = facts("AMD Radeon RX 6700 XT", Vendor::Amd, 12.0);
        let radeon = table(Goal::Balanced, &pc(&radeon, &defs, own.as_ref()), &base);
        assert_eq!(radeon.after("resolution", &base), "2560x1440");
        assert_eq!(radeon.after(CONSOLE, &base), SERIES_S);
        let filled = Measured {
            vram: Some(1.01),
            ..Measured::default()
        };
        let small = facts("NVIDIA GeForce RTX 5050", Vendor::Nvidia, 8.0);
        let filled = Pc {
            measured: Some(&filled),
            ..pc(&small, &defs, own.as_ref())
        };
        assert_eq!(
            table(Goal::Balanced, &filled, &base).after("texture_detail", &base),
            "1 level down",
            "DVR's own measure of a full card still wins"
        );
        let full_textures = setup_with(SERIES_S, "1920x1080", "quality", "default");
        let told = check(
            &filled,
            &full_textures,
            loads(Weight::Alike),
            &[],
            proof(&[], None),
        );
        assert_eq!((told.word, ids(&told)[0]), (Word::Edge, "cardFull"));
    }

    #[test]
    fn no_line_is_offered_without_a_source_and_a_text() {
        let texts = include_str!("../../src/i18n/messages/en/dvr.ts");
        let tune = &texts[texts.find("\n  tune: {").unwrap()..];
        let whys = &tune[tune.find("\n    why: {").unwrap()..];
        let whys = &whys[..whys.find("\n    },").unwrap()];
        let mut seen = BTreeSet::new();
        for (_, defs, own) in ports() {
            let kept = Kept::default();
            for &(gpu, vendor, gb) in CARDS {
                for measured in measures() {
                    for hdr in [None, Some(true), Some(false)] {
                        for state in STATES {
                            let f = facts(gpu, vendor, gb);
                            let pc = Pc {
                                measured: measured.as_ref(),
                                hdr,
                                look_ready: true,
                                budget_forced: true,
                                ..pc(&f, &defs, own.as_ref())
                            };
                            let base = |key: &str| kept_base(own.as_ref(), state, key, &kept);
                            for goal in GOALS {
                                seen.extend(
                                    table(goal, &pc, &base).wants.into_iter().map(|w| w.why),
                                );
                            }
                        }
                    }
                }
            }
        }
        seen.insert("goalBack");
        for (why, source) in SOURCES {
            assert!(seen.contains(why), "{why} is never used");
            assert!(source.len() > 10);
        }
        for why in seen {
            assert!(
                whys.contains(&format!("\n      {why}:")),
                "{why} has no text"
            );
        }
    }

    fn line_of(lines: &[Line], key: &str) -> Line {
        lines
            .iter()
            .find(|line| line.key == key)
            .cloned()
            .unwrap_or_else(|| panic!("{key} is not in {lines:?}"))
    }

    fn wrote(key: &str, from: &str, to: &str, mine: bool) -> Wrote {
        Wrote {
            key: key.into(),
            place: Place::Game,
            field: key.into(),
            from: from.into(),
            to: to.into(),
            mine,
            set: None,
        }
    }

    #[test]
    fn a_value_the_player_picked_is_told_apart_and_a_goal_comes_off_before_the_next() {
        let f = facts("NVIDIA GeForce RTX 5050", Vendor::Nvidia, 8.0);
        let (_, defs, own) = ports().remove(1);
        let pc = pc(&f, &defs, own.as_ref());
        let values = |key: &str| match key {
            "upscaler_mode" => "quality".to_owned(),
            "texture_detail" => "full".to_owned(),
            "crowd_density" => "100%".to_owned(),
            "upscaler" => "dlss".to_owned(),
            _ => base_of(own.as_ref(), &[], key),
        };
        let record = Record {
            set: [
                ("upscaler_mode".to_owned(), "quality".to_owned()),
                ("upscaler".to_owned(), "dlss".to_owned()),
            ]
            .into(),
            mine: ["texture_detail".to_owned()].into(),
        };
        let own_choice = |_: Place, _: &str, _: &str| false;
        let now = Now {
            record: &record,
            last: None,
            value: &values,
            own_choice: &own_choice,
        };
        let plan = |goal: Goal, now: &Now<'_>| {
            let t = table(goal, &pc, &|key| now.base(key));
            lines(&pc, now, &t)
        };
        let first = plan(Goal::Performance, &now);
        assert!(!line_of(&first, "upscaler_mode").mine, "DVR set it before");
        assert!(line_of(&first, "texture_detail").mine, "marked by hand");
        assert!(line_of(&first, "crowd_density").mine, "set outside DVR");
        assert!(!line_of(&first, "traffic_density").mine, "still untouched");

        let last = Applied {
            goal: Goal::Performance,
            wrote: vec![
                wrote("upscaler_mode", "quality", "performance", false),
                wrote("texture_detail", "full", "2 levels down", true),
                wrote("traffic_density", "default", "65%", false),
                wrote("draw_scale", "default", "80%", false),
                wrote("crowd_density", "100%", "65%", true),
            ],
            ..Applied::default()
        };
        let after = |key: &str| match key {
            "crowd_density" => "50%".to_owned(),
            _ => last
                .wrote
                .iter()
                .find(|w| w.key == key)
                .map_or_else(|| values(key), |w| w.to.clone()),
        };
        let record = Record {
            set: last
                .wrote
                .iter()
                .map(|w| (w.key.clone(), w.to.clone()))
                .collect(),
            mine: ["crowd_density".to_owned()].into(),
        };
        let now = Now {
            record: &record,
            last: Some(&last),
            value: &after,
            own_choice: &own_choice,
        };
        assert_eq!(now.base("texture_detail"), "full");
        assert_eq!(now.base("crowd_density"), "50%", "changed by hand since");
        let picture = plan(Goal::Picture, &now);
        let traffic = line_of(&picture, "traffic_density");
        assert_eq!(
            (traffic.from.as_str(), traffic.to.as_str(), traffic.back),
            ("65%", "default", true)
        );
        assert_eq!(line_of(&picture, "draw_scale").to, "default");
        assert_eq!(line_of(&picture, "upscaler_mode").to, "quality");
        assert!(!line_of(&picture, "texture_detail").mine);
        let crowd = line_of(&picture, "crowd_density");
        assert_eq!((crowd.from.as_str(), crowd.to.as_str()), ("50%", "100%"));
        assert!(crowd.mine && !crowd.back, "his own since, so only offered");
        let again = plan(Goal::Performance, &now);
        assert!(
            again
                .iter()
                .all(|line| last.wrote.iter().all(|w| w.key != line.key)),
            "{again:?}"
        );
    }

    #[test]
    fn taking_a_goal_off_puts_every_line_back_as_it_was() {
        let before = "\u{feff}[picture]\r\nupscaler_mode = quality ; mine\r\ntexture_detail = full\r\n\r\n[untested]\r\nlod_scale = 1\r\n";
        let mut text = before.to_owned();
        for (key, value, section) in [
            ("upscaler_mode", "performance", ini::Section::Picture),
            ("crowd_density", "65%", ini::Section::Picture),
            ("texture_upgrades_a_frame", "10", ini::Section::Untested),
        ] {
            text = ini::set(&text, key, value, section);
        }
        let keys = ["upscaler_mode", "crowd_density", "texture_upgrades_a_frame"];
        assert_eq!(ini_back(&text, Some(before), &keys), before);
        let changed = ini::set(
            &text,
            "texture_detail",
            "1 level down",
            ini::Section::Picture,
        );
        let back = ini_back(&changed, Some(before), &keys);
        assert_eq!(ini::current(&back, "texture_detail"), "1 level down");
        assert_eq!(ini::current(&back, "upscaler_mode"), "quality");
        assert!(!ini::has(&back, "crowd_density"));

        let own = "{\"launch\":{\"console\":\"series-x\",\"mipBias\":-0.5},\"theme\":\"dark\"}";
        let now = "{\"launch\":{\"console\":\"series-s\",\"mipBias\":-0.5,\"resolution\":\"2560x1440\"},\"theme\":\"light\"}";
        let back = object(&json_back(
            now,
            Some(own),
            &["launch.console", "launch.resolution"],
        ));
        assert_eq!(back["launch"]["console"], "series-x");
        assert_eq!(back["launch"]["mipBias"], -0.5);
        assert!(back["launch"].get("resolution").is_none());
        assert_eq!(back["theme"], "light", "what the player changed stays");
        let whole = |now: Option<&str>, touched: bool| {
            unwound(now, Some("a"), Some("b"), |_| "part".into(), touched)
        };
        assert_eq!(whole(Some("b"), true).as_deref(), Some("a"));
        assert_eq!(whole(Some("c"), true).as_deref(), Some("part"));
        assert_eq!(whole(Some("c"), false).as_deref(), Some("c"));
        assert_eq!(whole(None, true), None);
    }

    fn sessions() -> Vec<Session> {
        serde_json::from_str(include_str!("../fixtures/perf/player-sessions.json")).unwrap()
    }

    fn setup_with(console: &str, resolution: &str, mode: &str, textures: &str) -> Setup {
        Setup {
            console: console.into(),
            resolution: resolution.into(),
            upscaler: "dlss".into(),
            mode: mode.into(),
            textures: textures.into(),
            generation: "2x".into(),
        }
    }

    fn proof<'a>(sessions: &'a [Session], version: Option<&'a str>) -> Proof<'a> {
        Proof {
            sessions,
            since: None,
            version,
            bench: None,
            cards: cards_like("NVIDIA GeForce RTX 5050", 8.0),
            players: None,
        }
    }

    fn loads(weight: Weight) -> Load {
        Load {
            all: weight,
            memory: weight,
        }
    }

    fn ids(check: &Check) -> Vec<&'static str> {
        check.reasons.iter().map(|r| r.id).collect()
    }

    #[test]
    fn the_check_says_plainly_what_a_card_cannot_hold() {
        let (_, defs, own) = ports().remove(1);
        let word = |gb: f64, vendor: Vendor, gpu: &str, setup: &Setup| {
            let f = facts(gpu, vendor, gb);
            let pc = pc(&f, &defs, own.as_ref());
            let found = check(&pc, setup, loads(Weight::Alike), &[], proof(&[], None));
            (found.word, ids(&found)[0])
        };
        let rtx = "NVIDIA GeForce RTX 5050";
        let hd = |mode, textures| setup_with(SERIES_S, "1920x1080", mode, textures);
        assert_eq!(
            word(8.0, Vendor::Nvidia, rtx, &hd("balanced", "1 level down")),
            (Word::Fits, "cardFits")
        );
        assert_eq!(
            word(8.0, Vendor::Nvidia, rtx, &hd("balanced", "full")),
            (Word::Edge, "textures")
        );
        assert_eq!(
            word(
                8.0,
                Vendor::Nvidia,
                rtx,
                &setup_with(SERIES_S, "3840x2160", "quality", "1 level down")
            ),
            (Word::No, "output4k")
        );
        assert_eq!(
            word(
                8.0,
                Vendor::Nvidia,
                rtx,
                &setup_with(SERIES_X, "1920x1080", "quality", "1 level down")
            ),
            (Word::No, "consoleX")
        );
        assert_eq!(
            word(
                8.0,
                Vendor::Nvidia,
                rtx,
                &setup_with(SERIES_S, "2560x1440", "quality", "1 level down")
            ),
            (Word::Edge, "output1440")
        );
        assert_eq!(
            word(
                16.0,
                Vendor::Amd,
                "AMD Radeon RX 9070",
                &setup_with(SERIES_X, "2560x1440", "quality", "full")
            ),
            (Word::Edge, "radeonX")
        );
        assert_eq!(
            word(
                24.0,
                Vendor::Nvidia,
                "NVIDIA GeForce RTX 4090",
                &setup_with(SERIES_X, "3840x2160", "quality", "full")
            ),
            (Word::Fits, "cardFits")
        );
        assert_eq!(
            word(0.0, Vendor::Nvidia, rtx, &hd("balanced", "full")),
            (Word::Unknown, "cardUnknown")
        );
        let mut f = facts(rtx, Vendor::Nvidia, 8.0);
        f.ram_gb = 8.0;
        let low = check(
            &pc(&f, &defs, own.as_ref()),
            &hd("balanced", "1 level down"),
            loads(Weight::Alike),
            &["draw_scale".to_owned()],
            proof(&[], None),
        );
        assert_eq!(low.word, Word::Edge);
        assert!(ids(&low).contains(&"ramLow") && ids(&low).contains(&"portMissing"));
        assert_eq!(low.frames.source, Seen::None);
        assert_eq!(low.frames.from, None, "no number without a session");
        let cards = low.frames.cards.unwrap();
        assert_eq!((cards.from, cards.to, cards.reports), (15.0, 28.0, 3));
        assert_eq!(cards_like("NVIDIA GeForce RTX 5050", 16.0), None);
        assert_eq!(cards_like("NVIDIA GeForce RTX 9999", 8.0), None);
        assert_eq!(
            cards_like("NVIDIA GeForce RTX 4060 Laptop GPU", 8.0).map(|c| c.card),
            Some("RTX 4060".to_owned())
        );
    }

    #[test]
    fn real_sessions_of_an_rtx_5050_answer_for_every_goal() {
        let all = sessions();
        let (_, defs, own) = ports().remove(1);
        let f = facts("NVIDIA GeForce RTX 5050", Vendor::Nvidia, 8.0);
        let pc = pc(&f, &defs, own.as_ref());
        let version = Some("v0.8.1");
        let steady = setup_with(SERIES_S, "1920x1080", "balanced", "1 level down");
        let same = check(
            &pc,
            &steady,
            loads(Weight::Alike),
            &[],
            proof(&all, version),
        );
        assert_eq!(same.word, Word::Edge);
        assert_eq!(same.frames.source, Seen::Same);
        assert_eq!(same.frames.sessions, 2);
        assert_eq!((same.frames.from, same.frames.to), (Some(22.0), Some(23.6)));
        assert!(!ids(&same).contains(&"cardFits"), "one answer, not two");
        let full = same.reasons.iter().find(|r| r.id == "cardFull").unwrap();
        assert!(full.percent.is_some_and(|p| p > 1.0), "{full:?}");

        let emptier = check(
            &pc,
            &steady,
            loads(Weight::Lighter),
            &[],
            proof(&all, version),
        );
        assert_eq!(emptier.frames.source, Seen::Other, "the streets changed");
        let fresh = Proof {
            since: Some(1_798_085_000),
            ..proof(&all, version)
        };
        let since = check(&pc, &steady, loads(Weight::Alike), &[], fresh);
        assert_eq!(
            (since.frames.source, since.frames.sessions),
            (Seen::Same, 1)
        );

        let lighter = setup_with(SERIES_S, "1920x1080", "performance", "2 levels down");
        let frames = check(
            &pc,
            &lighter,
            loads(Weight::Lighter),
            &[],
            proof(&all, version),
        );
        assert_eq!(frames.word, Word::Fits, "{frames:?}");
        assert_eq!(frames.frames.source, Seen::Other);
        assert_eq!(frames.frames.sessions, 5);
        assert!(ids(&frames).contains(&"cardLighter"));

        let sharper = setup_with(SERIES_S, "1920x1080", "quality", "1 level down");
        let picture = check(
            &pc,
            &sharper,
            loads(Weight::Heavier),
            &[],
            proof(&all, version),
        );
        assert_eq!(picture.word, Word::Edge);
        assert!(ids(&picture).contains(&"cardFull"));
    }

    fn applied(goal: Goal, at: u64, mode: &str, textures: &str) -> Applied {
        Applied {
            goal,
            at,
            was: setup_with(SERIES_S, "1920x1080", "quality", "full"),
            setup: setup_with(SERIES_S, "1920x1080", mode, textures),
            ..Applied::default()
        }
    }

    #[test]
    fn the_result_after_play_is_read_from_real_sessions() {
        let all = sessions();
        let upto =
            |at: u64| -> Vec<Session> { all.iter().filter(|s| s.at <= at).cloned().collect() };
        let performance = applied(
            Goal::Performance,
            1_797_825_000,
            "performance",
            "2 levels down",
        );
        let waiting = outcome(&performance, &upto(1_797_739_136), &[]);
        assert_eq!((waiting.kind, waiting.fps), (Kind::Waiting, None));
        let helped = outcome(&performance, &upto(1_797_825_789), &[]);
        assert_eq!(helped.kind, Kind::Yes, "{helped:?}");
        assert_eq!((helped.fps, helped.base), (Some(28.7), Some(22.6)));
        assert_eq!(helped.pct, Some(27.0));
        assert!(helped
            .memory
            .is_some_and(|[was, now]| was > 0.95 && now < 0.9));
        assert!(!helped.updated && helped.moved && helped.next.is_empty());

        let odd = outcome(
            &applied(Goal::Performance, 1_797_739_000, "", "default"),
            &upto(1_797_739_136),
            &[],
        );
        assert_eq!((odd.kind, odd.low), (Kind::Even, None), "{odd:?}");

        let none = outcome(
            &applied(Goal::Performance, 1_798_061_000, "balanced", "1 level down"),
            &all,
            &[],
        );
        assert_eq!(none.kind, Kind::Even, "{none:?}");
        assert_eq!(none.sessions, 2);
        assert_eq!(none.next, [Next::Undo, Next::Balanced]);
        let picture = outcome(
            &applied(Goal::Picture, 1_798_061_000, "balanced", "1 level down"),
            &all,
            &[],
        );
        assert_eq!(picture.kind, Kind::Yes);
        let changed = outcome(
            &applied(Goal::Balanced, 1_798_061_000, "balanced", "full"),
            &all,
            &[],
        );
        assert_eq!((changed.kind, changed.pct), (Kind::Changed, None));
        let first = outcome(
            &applied(Goal::Balanced, 1_798_061_000, "balanced", "1 level down"),
            &all.iter()
                .filter(|s| s.at > 1_798_061_000)
                .cloned()
                .collect::<Vec<_>>(),
            &[],
        );
        assert_eq!((first.kind, first.base), (Kind::First, None));
        let mut slower = all.clone();
        for s in slower.iter_mut().filter(|s| s.at > 1_798_061_000) {
            s.stats.as_mut().unwrap().median = 15.0;
            s.version = Some("v0.9.0".into());
        }
        let worse = outcome(
            &applied(Goal::Picture, 1_798_061_000, "balanced", "1 level down"),
            &slower,
            &[],
        );
        assert_eq!(worse.kind, Kind::No);
        assert!(worse.updated, "the port was updated in between");
        assert_eq!(worse.next, [Next::Undo, Next::Balanced]);
    }

    #[test]
    fn two_sessions_with_the_same_settings_stay_inside_the_noise() {
        let mut pairs: BTreeMap<String, Vec<f64>> = BTreeMap::new();
        for s in sessions().iter().filter(|s| counted(s)) {
            pairs
                .entry(s.settings.clone())
                .or_default()
                .push(s.stats.as_ref().unwrap().median);
        }
        let measured = [(25.7, 24.2), (22.1, 21.6), (17.3, 17.8)];
        for (a, b) in measured {
            let gap = f64::abs(a - b) / a * 100.0;
            assert!(gap < REAL_CHANGE, "{a} {b}: {gap}");
        }
        for same in pairs.values().filter(|same| same.len() > 1) {
            let gap = (same[0] - same[1]).abs() / same[0] * 100.0;
            assert!(gap < REAL_CHANGE, "{same:?}");
        }
    }

    #[test]
    fn a_camera_path_run_with_both_setups_gives_the_measured_change() {
        let was = setup_with(SERIES_S, "1920x1080", "quality", "full");
        let now = setup_with(SERIES_S, "1920x1080", "performance", "2 levels down");
        let run = |setup: &Setup, fps: f64, started: u64, warmup: bool| crate::virage::Entry {
            id: started.to_string(),
            record: crate::virage::Record {
                batch: "b".into(),
                repo: "skuza-oss/vodka".into(),
                track: "jason-house".into(),
                variant: 0,
                repeat: 1,
                warmup,
                started,
                secs: None,
                status: "complete".into(),
                code: None,
                reason: None,
                settings: track_values(setup)
                    .into_iter()
                    .map(|(k, v)| (k.to_owned(), v))
                    .collect(),
                port: Some("v0.8.1".into()),
                virage: "1".into(),
                card: None,
            },
            track_hash: None,
            numbers: Some(crate::virage::Numbers {
                fps,
                p95_ms: 40.0,
                p99_ms: 50.0,
            }),
            passes: Vec::new(),
        };
        let runs = [
            run(&was, 10.0, 1, true),
            run(&was, 20.0, 2, false),
            run(&was, 22.0, 3, false),
            run(&now, 25.2, 4, false),
        ];
        let found = bench_change(&runs, &was, &now).unwrap();
        assert_eq!((found.before, found.after, found.pct), (21.0, 25.2, 20.0));
        assert_eq!(bench_change(&runs[..3], &was, &now), None);
        let done = Applied {
            goal: Goal::Performance,
            at: 4,
            was: was.clone(),
            setup: now.clone(),
            ..Applied::default()
        };
        let told = outcome(&done, &[], &runs);
        assert_eq!((told.kind, told.fps), (Kind::Yes, None));
        assert_eq!(told.bench, Some(found.clone()));
        assert_eq!(outcome(&done, &[], &runs[..3]).kind, Kind::Waiting);
        assert_eq!(bench_change(&runs, &was, &was), None);
    }

    #[test]
    #[ignore]
    fn real_player_files() {
        let root = PathBuf::from(std::env::var("DVR_REAL").unwrap());
        let source = crate::larp_schema::for_repo(&root.join("vodka-src")).unwrap();
        let mut ports = ports();
        let whiskey = ports.remove(4);
        let mandy = ports.remove(3);
        let vodka = ports.remove(1);
        for (dir, defs, own) in [
            ("skuza-oss_vodka", source, vodka.2),
            ("ProjectLeonida_mandy", mandy.1, mandy.2),
            ("thelucyyferr_whiskey", whiskey.1, whiskey.2),
        ] {
            let dir = root.join(dir);
            let text = std::fs::read_to_string(dir.join("settings.ini")).unwrap();
            let record = tune::read_record(&dir.join("settings.ini"));
            let measured = tune::read_measured(&dir.join("measured.json"));
            let all = crate::perf_check::load(&dir);
            let version = all.last().and_then(|s| s.version.clone());
            let mut f = facts("NVIDIA GeForce RTX 5050", Vendor::Nvidia, 8.0);
            f.threads = 20;
            let pc = Pc {
                measured: measured.as_ref(),
                ..pc(&f, &defs, own.as_ref())
            };
            let value = |key: &str| match base_of(own.as_ref(), &[], key) {
                found if found == DEFAULT => ini::current(&text, key),
                found => found,
            };
            let own_choice = |_: Place, _: &str, _: &str| false;
            let now = Now {
                record: &record,
                last: None,
                value: &value,
                own_choice: &own_choice,
            };
            println!("== {} sessions {}", dir.display(), all.len());
            for goal in GOALS {
                let table = table(goal, &pc, &|key| now.base(key));
                let lines = lines(&pc, &now, &table);
                for all_lines in [false, true] {
                    let chosen: Vec<&Line> =
                        lines.iter().filter(|l| all_lines || !l.mine).collect();
                    let setup = setup(&|key| {
                        chosen
                            .iter()
                            .find(|l| l.key == key)
                            .map_or_else(|| value(key), |l| l.to.clone())
                    });
                    let steps: Vec<Step> = chosen
                        .iter()
                        .map(|l| Step {
                            key: l.key.clone(),
                            from: l.from.clone(),
                            to: l.to.clone(),
                        })
                        .collect();
                    let found = check(
                        &pc,
                        &setup,
                        load_of(&steps),
                        &table.missing,
                        proof(&all, version.as_deref()),
                    );
                    println!(
                        "{goal:?} all {all_lines}: {:?} {:?} frames {:?} {:?}-{:?} of {} {:?}",
                        found.word,
                        found
                            .reasons
                            .iter()
                            .map(|r| (r.id, r.percent))
                            .collect::<Vec<_>>(),
                        found.frames.source,
                        found.frames.from,
                        found.frames.to,
                        found.frames.sessions,
                        found.frames.weight,
                    );
                }
                for l in &lines {
                    println!(
                        "    {} {} -> {} ({}){}",
                        l.key,
                        l.from,
                        l.to,
                        l.why,
                        if l.mine { " his own" } else { "" }
                    );
                }
            }
            for s in all.iter().filter(|s| counted(s)) {
                let Some(facts) = s.frames.as_ref().map(|frames| &frames.facts) else {
                    continue;
                };
                let done = applied(Goal::Performance, s.at, &facts.mode, &facts.textures);
                let upto: Vec<Session> = all.iter().filter(|x| x.at <= s.at).cloned().collect();
                let found = outcome(&done, &upto, &[]);
                println!(
                    "applied before {}: {:?} {:?} was {:?} ({:?}%)",
                    s.at, found.kind, found.fps, found.base, found.pct
                );
            }
        }
    }
}
