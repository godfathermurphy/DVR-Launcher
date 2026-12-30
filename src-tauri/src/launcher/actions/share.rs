use super::*;
use crate::share_settings::{self as code, Choices, Group, Line, Setting};
use serde::{Deserialize, Serialize};

const BEFORE: &str = "dvr-share-before.json";
const OWN_LEFT_OUT: &[&str] = &["language", "cpu_profile", "quad_prewarm", "trophies"];
const GAME_LEFT_OUT: &[&str] = &["language", "memory_warning", "quiet_behind"];
const PICTURES: &[&str] = &["png", "jpg", "jpeg", "webp", "bmp", "gif"];
const MAX_PICTURE: u64 = 16 * 1024 * 1024;
const SETTLE_SECS: u64 = 120;
const OWN_GROUPS_LEFT_OUT: &[&str] = &["controls"];
const OUTPUTS: &[(&str, OutputResolution)] = &[
    ("Default", OutputResolution::Default),
    ("Screen", OutputResolution::Screen),
    ("P720", OutputResolution::P720),
    ("P936", OutputResolution::P936),
    ("P1080", OutputResolution::P1080),
    ("P1440", OutputResolution::P1440),
    ("P2160", OutputResolution::P2160),
];
const MEMORY: &[(&str, MemorySaver)] = &[
    ("Normal", MemorySaver::Normal),
    ("Light", MemorySaver::Light),
    ("VeryLight", MemorySaver::VeryLight),
];
const DLSS: &[(&str, crate::launch_profile::DlssModel)] = &[
    ("J", crate::launch_profile::DlssModel::J),
    ("K", crate::launch_profile::DlssModel::K),
    ("L", crate::launch_profile::DlssModel::L),
    ("M", crate::launch_profile::DlssModel::M),
];

#[derive(Default, Serialize, Deserialize)]
struct Before {
    #[serde(default)]
    dvr: Option<DvrBefore>,
    #[serde(default)]
    look: Option<LookBefore>,
}

#[derive(Serialize, Deserialize)]
struct DvrBefore {
    graphics: Option<GraphicsSettings>,
    switches: Option<String>,
    script_options: Option<crate::script_preset::Options>,
}

#[derive(Serialize, Deserialize)]
struct LookBefore {
    look: String,
    custom: Option<Vec<(String, f64)>>,
    #[serde(default)]
    performance: Option<bool>,
}

#[derive(Clone, Copy)]
pub(super) struct Parts {
    pub game: bool,
    pub dvr: bool,
    pub look: bool,
}

impl Parts {
    fn has(self, group: Group) -> bool {
        match group {
            Group::Game | Group::Own => self.game,
            Group::Dvr | Group::Switches => self.dvr,
            Group::Look => self.look,
        }
    }
}

struct Here {
    made: code::Made,
    settings: Vec<Setting>,
    defs: Vec<crate::larp_schema::Def>,
    path: Option<PathBuf>,
    text: Option<String>,
    own: Option<crate::port_settings::Own>,
    reshade: Option<(PathBuf, PathBuf)>,
    tune: Vec<(&'static str, f64)>,
    mods: Vec<code::ModNote>,
    cars: Vec<crate::car_notes::CarNote>,
    mods_here: bool,
    exe: Option<PathBuf>,
    facts: crate::auto_tune::Facts,
}

const SETUPS: &str = "dvr-setups";
const SETUP_KINDS: &[&str] = &["import", "mine", "switch"];
const MAX_SETUP_NAME: usize = 40;
const MAX_SETUPS: usize = 30;
const MAX_ADDED: usize = 40;

struct Setup {
    id: String,
    kind: String,
    from: String,
    name: String,
    at: u64,
    shared: code::Shared,
    added: Vec<String>,
}

fn setup_name(text: &str) -> String {
    let words: Vec<&str> = text
        .split(|c: char| c.is_whitespace() || c.is_control())
        .filter(|word| !word.is_empty())
        .collect();
    let name: String = words.join(" ").chars().take(MAX_SETUP_NAME).collect();
    name.trim_end().to_owned()
}

fn is_on(setup: &Setup, here: &Here) -> bool {
    code::plan(&setup.shared, &here.settings).lines.is_empty()
        && setup
            .shared
            .mods
            .iter()
            .all(|m| here.mods.iter().any(|h| h.id == m.id && h.off == m.off))
}

fn version_of(installed: &crate::dvr_mod_install::Installed) -> String {
    if installed.tag == "found" {
        String::new()
    } else {
        installed
            .version
            .clone()
            .unwrap_or_else(|| installed.tag.clone())
    }
}

fn setups_dir(repo: &str) -> PathBuf {
    project_state(repo).join(SETUPS)
}

fn setup_id(id: &str) -> bool {
    (1..=32).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_digit())
}

fn read_setup(repo: &str, id: &str) -> Option<Setup> {
    if !setup_id(id) {
        return None;
    }
    let path = setups_dir(repo).join(format!("{id}.json"));
    if std::fs::metadata(&path).ok()?.len() > code::MAX_CODE as u64 {
        return None;
    }
    let value: Value = serde_json::from_str(&std::fs::read_to_string(&path).ok()?).ok()?;
    let object = value.as_object()?;
    if object.get("v").and_then(Value::as_u64) != Some(1) {
        return None;
    }
    let kind = object
        .get("kind")
        .and_then(Value::as_str)
        .filter(|kind| SETUP_KINDS.contains(kind))?
        .to_owned();
    let added = object
        .get("added")
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(Value::as_str)
                .filter(|id| code::mod_id(id) && !code::blocked(id))
                .take(MAX_ADDED)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();
    Some(Setup {
        id: id.to_owned(),
        kind,
        from: object
            .get("from")
            .and_then(Value::as_str)
            .map(code::port_name)
            .unwrap_or_default(),
        name: object
            .get("name")
            .and_then(Value::as_str)
            .map(setup_name)
            .unwrap_or_default(),
        at: object.get("at").and_then(Value::as_u64).unwrap_or(0),
        shared: code::read(object).shared,
        added,
    })
}

fn write_setup(repo: &str, setup: &Setup) -> Result<(), String> {
    let mut value = code::to_json(&setup.shared);
    if let Some(object) = value.as_object_mut() {
        object.insert("kind".into(), json!(setup.kind));
        object.insert("from".into(), json!(setup.from));
        object.insert("name".into(), json!(setup.name));
        object.insert("at".into(), json!(setup.at));
        object.insert("added".into(), json!(setup.added));
    }
    let text = serde_json::to_string_pretty(&value).map_err(|e| e.to_string())?;
    let path = setups_dir(repo).join(format!("{}.json", setup.id));
    crate::auto_tune::write_atomic(&path, &text)
        .map_err(|error| msg!("Could not save the settings file: {error}"))
}

fn setups(repo: &str) -> Vec<Setup> {
    let mut out: Vec<Setup> = std::fs::read_dir(setups_dir(repo))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            read_setup(repo, name.strip_suffix(".json")?)
        })
        .collect();
    out.sort_by(|a, b| b.at.cmp(&a.at).then_with(|| b.id.cmp(&a.id)));
    out
}

fn setup_view(setup: &Setup, here: Option<&Here>) -> Value {
    let settings: usize = setup
        .shared
        .values
        .iter()
        .filter(|(group, _)| **group != Group::Look)
        .map(|(_, entries)| entries.len())
        .sum();
    json!({
        "id": setup.id,
        "kind": setup.kind,
        "from": setup.from,
        "name": setup.name,
        "on": here.is_some_and(|here| is_on(setup, here)),
        "at": setup.at,
        "settings": settings,
        "mods": setup.shared.mods.len(),
        "look": setup.shared.values.contains_key(&Group::Look),
    })
}

pub(super) fn before_path(repo: &str) -> PathBuf {
    project_state(repo).join(BEFORE)
}

pub(super) fn kept(repo: &str) -> bool {
    before_path(repo).is_file()
}

fn on(flag: bool) -> String {
    if flag { "on" } else { "off" }.to_owned()
}

fn vendor_name(vendor: Option<crate::system::Vendor>) -> &'static str {
    use crate::system::Vendor;
    match vendor {
        Some(Vendor::Nvidia) => "nvidia",
        Some(Vendor::Amd) => "amd",
        Some(Vendor::Intel) => "intel",
        Some(Vendor::Apple) => "apple",
        Some(Vendor::Other) => "other",
        None => "",
    }
}

fn tier_name(vram_gb: f64) -> &'static str {
    use crate::auto_tune::Tier;
    match crate::auto_tune::tier(vram_gb) {
        Some(Tier::Small) => "4",
        Some(Tier::Gb6) => "6",
        Some(Tier::Gb8) => "8",
        Some(Tier::Gb12) => "12",
        Some(Tier::Gb16) => "16",
        None => "",
    }
}

fn family_name(exe: Option<&Path>, larp: bool) -> &'static str {
    use crate::dvr_mod_install::Family;
    match exe.and_then(Family::of) {
        Some(Family::Larp | Family::Vodka) => "larp",
        Some(Family::Mandy) => "mandy",
        Some(Family::Victory) => "victory",
        Some(Family::Darner) => "darner",
        None if larp => "larp",
        None => "other",
    }
}

fn shown_family(family: &str) -> &'static str {
    match family {
        "larp" => "LarpCity",
        "mandy" => "Mandy",
        "victory" => "VIctory",
        "darner" => "Darner",
        _ => "",
    }
}

fn aimed(mut shared: code::Shared, goal: &str) -> code::Shared {
    shared.made.goal = code::GOALS
        .iter()
        .find(|g| **g == goal)
        .map(|g| (*g).to_owned())
        .unwrap_or_default();
    shared.made.port = crate::share_code::port_title(&shared.made.port);
    shared
}

fn measured_now(
    last: &crate::perf_check::Session,
    text: Option<&str>,
    touched: Option<u64>,
) -> Option<f64> {
    let stats = last
        .stats
        .as_ref()
        .filter(|_| last.counts && !last.settings_moved)?;
    let then = &last.frames.as_ref()?.facts;
    let now = crate::frame_causes::frames(crate::frame_causes::Sources {
        settings: text,
        observed: None,
        env: &[],
        caps: Vec::new(),
        fps: None,
        low: None,
        minutes: None,
        memory: None,
        card_gb: None,
        waits: 0,
        moved: false,
    })
    .facts;
    let ended = last.at + u64::from(stats.secs) + SETTLE_SECS;
    let same = (then.generation, &then.mode, &then.textures)
        == (now.generation, &now.mode, &now.textures)
        && (then.neural, then.ray_reconstruction, then.frame_warp)
            == (now.neural, now.ray_reconstruction, now.frame_warp)
        && touched.is_none_or(|at| at <= ended);
    (same && stats.median > 0.0).then_some(stats.median)
}

fn names<T>(list: &[(&'static str, T)]) -> Vec<&'static str> {
    list.iter().map(|(name, _)| *name).collect()
}

fn dvr_settings(
    g: &GraphicsSettings,
    larp: bool,
    own: Option<&crate::port_settings::Own>,
) -> Vec<Setting> {
    let owned = |key: &str| own.is_some_and(|own| own.field_choices(key).is_some());
    let r = &g.runtime;
    let mut out = Vec::new();
    let mut add = |key: &str, choices: Choices, now: String| {
        out.push(Setting::new(Group::Dvr, key, choices, now));
    };
    if !owned("console") {
        add(
            "console",
            Choices::list(&["series-s", "series-x"]),
            if g.series_s { "series-s" } else { "series-x" }.to_owned(),
        );
    }
    if larp {
        if !owned("fps_cap") {
            let rates = std::iter::once(crate::larp_settings::DEFAULT.to_owned())
                .chain(
                    crate::launch_profile::FRAME_RATES
                        .iter()
                        .map(u32::to_string),
                )
                .collect();
            let now = r.frame_rate.map_or_else(
                || crate::larp_settings::DEFAULT.to_owned(),
                |n| n.to_string(),
            );
            add("frame_rate", Choices::List(rates), now);
        }
        if !owned("dlss_preset") {
            let models = std::iter::once(crate::larp_settings::DEFAULT)
                .chain(DLSS.iter().map(|(name, _)| *name))
                .map(str::to_owned)
                .collect();
            let now = DLSS
                .iter()
                .find(|(_, m)| Some(*m) == r.dlss_model)
                .map_or(crate::larp_settings::DEFAULT, |(name, _)| name);
            add("dlss_model", Choices::List(models), now.to_owned());
        }
        add(
            "fsr_auto_exposure",
            Choices::Switch,
            on(r.fsr_auto_exposure),
        );
        if !owned("anti_freeze_wait") {
            add("smooth_shaders", Choices::Switch, on(r.smooth_shaders));
        }
        if !owned("stream_budget") {
            add("stream_budget", Choices::Switch, on(r.stream_budget));
        }
        if !owned("skip_intro") {
            add("skip_intro", Choices::Switch, on(r.skip_intro));
        }
    } else {
        add(
            "render_scale",
            Choices::Range {
                min: 0.25,
                max: 1.0,
                step: 0.05,
            },
            code::number_text(f64::from(g.render_scale)),
        );
        let output = OUTPUTS
            .iter()
            .find(|(_, o)| *o == g.output)
            .map_or("Default", |(n, _)| n);
        add("output", Choices::list(&names(OUTPUTS)), output.to_owned());
        let memory = MEMORY
            .iter()
            .find(|(_, m)| *m == g.memory)
            .map_or("Normal", |(n, _)| n);
        add("memory", Choices::list(&names(MEMORY)), memory.to_owned());
        add("fix_8gb", Choices::Switch, on(g.fix_8gb));
        add("bright_shadows", Choices::Switch, on(g.bright_shadows));
        add("fullscreen", Choices::Switch, on(g.fullscreen));
    }
    out
}

fn set_dvr(g: &mut GraphicsSettings, key: &str, value: &str) {
    let flag = value == "on";
    match key {
        "console" => g.series_s = value == "series-s",
        "frame_rate" => {
            g.runtime.frame_rate = value
                .parse()
                .ok()
                .filter(|n| crate::launch_profile::FRAME_RATES.contains(n))
        }
        "dlss_model" => {
            g.runtime.dlss_model = DLSS.iter().find(|(n, _)| *n == value).map(|(_, m)| *m)
        }
        "fsr_auto_exposure" => g.runtime.fsr_auto_exposure = flag,
        "smooth_shaders" => g.runtime.smooth_shaders = flag,
        "stream_budget" => g.runtime.stream_budget = flag,
        "skip_intro" => g.runtime.skip_intro = flag,
        "render_scale" => {
            if let Some(scale) = value.parse::<f32>().ok().filter(|s| s.is_finite()) {
                g.render_scale = scale.clamp(0.25, 1.0);
            }
        }
        "output" => {
            if let Some((_, output)) = OUTPUTS.iter().find(|(n, _)| *n == value) {
                g.output = *output;
            }
        }
        "memory" => {
            if let Some((_, memory)) = MEMORY.iter().find(|(n, _)| *n == value) {
                g.memory = *memory;
            }
        }
        "fix_8gb" => g.fix_8gb = flag,
        "bright_shadows" => g.bright_shadows = flag,
        "fullscreen" => g.fullscreen = flag,
        _ => {}
    }
}

pub(super) fn read_code_file(path: &str) -> Result<Value, String> {
    let file = Path::new(path);
    let open = |error: std::io::Error| {
        let path = file.display();
        msg!("Could not open {path}: {error}")
    };
    let size = std::fs::metadata(file).map_err(open)?.len();
    let picture = file
        .extension()
        .is_some_and(|e| PICTURES.iter().any(|p| e.eq_ignore_ascii_case(p)));
    if picture && size <= MAX_PICTURE {
        let bytes = std::fs::read(file).map_err(open)?;
        return Ok(json!({ "picture": code::base64url(&bytes) }));
    }
    if size > code::MAX_CODE as u64 {
        return Ok(json!({ "refused": code::Refused::TooBig }));
    }
    let bytes = std::fs::read(file).map_err(open)?;
    Ok(match String::from_utf8(bytes) {
        Ok(text) => json!({ "code": text.trim_start_matches('\u{feff}').trim() }),
        Err(_) => json!({ "refused": code::Refused::NotCode }),
    })
}

pub(super) fn save_code_file(path: &str, view: Value) -> Result<Value, String> {
    let Some(text) = view["code"].as_str() else {
        return Ok(view);
    };
    let mut file = PathBuf::from(path);
    if !file
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(code::EXTENSION))
    {
        file.as_mut_os_string()
            .push(format!(".{}", code::EXTENSION));
    }
    std::fs::write(&file, format!("{text}\n"))
        .map_err(|error| msg!("Could not save the settings file: {error}"))?;
    Ok(Value::Null)
}

impl App {
    fn share_here(&self, repo: &str) -> Result<Here, String> {
        let p = self.project(repo)?;
        let TuneInputs {
            facts,
            defs,
            path,
            larp,
            own,
            ..
        } = self.tune_inputs(repo)?;
        let exe = dev_program(&p);
        let shown_exe = project_exe(&p).ok();
        let family = family_name(exe.as_deref(), larp);
        let launcher = own.as_ref().map_or("", crate::port_settings::Own::launcher);
        let port = if !p.custom && p.is_git() && !p.repo.contains("://") {
            code::port_name(&p.name)
        } else if !launcher.is_empty() {
            launcher.to_owned()
        } else {
            shown_family(family).to_owned()
        };
        let made = code::Made {
            app: env!("CARGO_PKG_VERSION").to_owned(),
            family: family.to_owned(),
            port,
            launcher: launcher.to_owned(),
            vendor: vendor_name(facts.vendor).to_owned(),
            vram: tier_name(facts.vram_gb).to_owned(),
            goal: String::new(),
        };
        let mut settings = Vec::new();
        let text = path
            .as_deref()
            .filter(|_| larp)
            .and_then(|path| std::fs::read_to_string(path).ok());
        let effective = self.effective_switches(repo);
        let standalone = p.runs_standalone()
            && shown_exe
                .as_deref()
                .and_then(crate::launch_profile::for_program)
                .is_none();
        if !standalone {
            settings.extend(dvr_settings(
                &self.saved.graphics_for(repo),
                larp,
                own.as_ref(),
            ));
        }
        if let Some(own) = own.as_ref() {
            for field in own.view().fields {
                if OWN_LEFT_OUT.contains(&field.key)
                    || OWN_GROUPS_LEFT_OUT.contains(&field.group)
                    || code::blocked(field.key)
                {
                    continue;
                }
                let Some(choices) = own.field_choices(field.key) else {
                    continue;
                };
                let choices = if choices.is_empty() {
                    Choices::Switch
                } else {
                    code::with_now(
                        choices.iter().map(|c| (*c).to_owned()).collect(),
                        &field.value,
                    )
                };
                settings.push(Setting::new(Group::Own, field.key, choices, field.value));
            }
        }
        if larp && path.is_some() {
            for d in &defs {
                if code::blocked(&d.key)
                    || GAME_LEFT_OUT.contains(&d.key.as_str())
                    || own.as_ref().is_some_and(|own| own.owns(&d.key))
                {
                    continue;
                }
                let now = match (&d.env, d.launch_only) {
                    (Some(env), true) if !code::blocked(env) => {
                        crate::larp_settings::switch_value(&effective, env)
                    }
                    (_, true) => continue,
                    _ => text.as_deref().map_or_else(
                        || crate::larp_settings::DEFAULT.to_owned(),
                        |text| crate::larp_settings::current(text, &d.key),
                    ),
                };
                let mut choices = d.choices.clone();
                if !choices.iter().any(|c| c == crate::larp_settings::DEFAULT) {
                    choices.push(crate::larp_settings::DEFAULT.to_owned());
                }
                settings.push(Setting::new(
                    Group::Game,
                    &d.key,
                    code::with_now(choices, &now),
                    now,
                ));
            }
        }
        if larp {
            let offered = shown_exe
                .as_deref()
                .and_then(crate::launch_profile::switches_in);
            for s in code::PORT_SWITCHES {
                if (own.is_some() && !s.beside)
                    || offered
                        .as_ref()
                        .is_some_and(|found| !found.contains(&s.key))
                {
                    continue;
                }
                settings.push(Setting::new(
                    Group::Switches,
                    s.id,
                    Choices::Switch,
                    on(code::switch_on(Some(&effective), s)),
                ));
            }
        }
        let reshade = reshade_dir(&p)
            .map(|dir| (dir, reshade_store(&p.repo)))
            .filter(|(dir, store)| crate::reshade::state(dir, store).installed);
        let mut tune = Vec::new();
        if let Some((dir, store)) = reshade.as_ref() {
            let state = crate::reshade::state(dir, store);
            tune = state
                .tune
                .map(|list| list.into_iter().map(|t| (t.id, t.value)).collect())
                .unwrap_or_default();
            settings.push(Setting::new(
                Group::Look,
                "look",
                Choices::list(code::LOOKS),
                state.look,
            ));
            settings.push(Setting::new(
                Group::Look,
                "performance",
                Choices::Switch,
                on(state.performance),
            ));
            for a in crate::reshade::ADJUSTS {
                let now = tune
                    .iter()
                    .find(|(id, _)| *id == a.id)
                    .map_or(0.0, |(_, v)| *v);
                settings.push(Setting::new(
                    Group::Look,
                    a.id,
                    Choices::Range {
                        min: a.min,
                        max: a.max,
                        step: a.step,
                    },
                    code::number_text(now),
                ));
            }
        }
        let port = self.dvr_port(repo).ok().flatten();
        let mods_here = port.is_some();
        let cars = port
            .as_ref()
            .map(crate::dvr_cars::notes)
            .unwrap_or_default();
        let mods = port
            .map(|port| crate::dvr_mod_engine::library(Some(&port)).mods)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|m| {
                let installed = m.installed?;
                Some(code::ModNote {
                    version: version_of(&installed),
                    off: installed.off,
                    id: m.id,
                    source: m.key,
                })
            })
            .collect();
        Ok(Here {
            made,
            settings,
            defs,
            path,
            text,
            own,
            reshade,
            tune,
            mods,
            cars,
            mods_here,
            exe: shown_exe,
            facts,
        })
    }

    fn share_base(
        &self,
        repo: &str,
        setup: Option<&str>,
    ) -> Result<Option<(code::Shared, bool)>, String> {
        match setup {
            Some(id) => {
                let mods_here = self.dvr_port(repo).ok().flatten().is_some();
                Ok(read_setup(repo, id).map(|setup| {
                    let ids: Vec<String> = setup.shared.mods.iter().map(|m| m.id.clone()).collect();
                    (code::narrow(&setup.shared, |_| true, &ids), mods_here)
                }))
            }
            None => {
                let here = self.share_here(repo)?;
                let mut base = code::export(here.made, &here.settings, here.mods);
                base.cars = here.cars;
                Ok(Some((base, here.mods_here)))
            }
        }
    }

    pub(super) fn share_export(
        &self,
        repo: &str,
        parts: Parts,
        mods: &[String],
        cars: &[String],
        setup: Option<&str>,
        goal: &str,
    ) -> Result<Value, String> {
        let Some((base, mods_here)) = self.share_base(repo, setup)? else {
            return Ok(json!({ "refused": code::Refused::Damaged }));
        };
        let shared = aimed(
            code::with_cars(code::narrow(&base, |g| parts.has(g), mods), cars),
            goal,
        );
        let text = match code::encode(&shared) {
            Ok(text) => text,
            Err(why) => return Ok(json!({ "refused": why })),
        };
        let shown: Vec<Value> = crate::share_code::changed(&shared)
            .into_iter()
            .map(|(group, key, value)| json!({ "group": group, "key": key, "value": value }))
            .collect();
        let gpu = self.tune_facts().gpu;
        let count = |shared: &code::Shared, groups: &[Group]| -> usize {
            groups
                .iter()
                .filter_map(|g| shared.values.get(g))
                .map(std::collections::BTreeMap::len)
                .sum()
        };
        Ok(json!({
            "code": text,
            "made": shared.made,
            "shown": shown,
            "gpu": gpu,
            "fps": setup.is_none().then(|| self.share_fps(repo)).flatten(),
            "parts": {
                "game": count(&base, &[Group::Game, Group::Own]),
                "dvr": count(&base, &[Group::Dvr, Group::Switches]),
                "look": count(&base, &[Group::Look]),
            },
            "settings": count(&shared, &[Group::Game, Group::Own, Group::Dvr, Group::Switches]),
            "look": count(&shared, &[Group::Look]) > 0,
            "mods": shared.mods.len(),
            "installed": base.mods,
            "cars": base.cars,
            "cars_shared": shared.cars.len(),
            "mods_here": mods_here,
        }))
    }

    fn share_fps(&self, repo: &str) -> Option<f64> {
        let p = self.project(repo).ok()?;
        let sessions = crate::perf_check::load(&project_state(&p.repo));
        let path = self.larp_settings_file(repo).ok()?;
        let text = std::fs::read_to_string(&path).ok();
        let changed = |path: &Path| {
            let at = std::fs::metadata(path).and_then(|m| m.modified()).ok()?;
            Some(at.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs())
        };
        let own = dev_program(&p)
            .as_deref()
            .and_then(crate::port_settings::own)
            .and_then(|own| changed(&own.path));
        measured_now(sessions.last()?, text.as_deref(), changed(&path).max(own))
    }

    fn can_undo(&self, repo: &str, here: &Here) -> bool {
        kept(repo)
            || here.path.as_deref().is_some_and(|path| {
                crate::auto_tune::has_backup(path)
                    || Self::budget_mark(Some(path)).is_some_and(|mark| mark.is_file())
            })
            || here
                .own
                .as_ref()
                .is_some_and(crate::port_settings::Own::has_backup)
    }

    fn share_view(
        &self,
        repo: &str,
        decoded: &code::Decoded,
        here: &Here,
        applied: usize,
    ) -> Value {
        let plan = code::plan(&decoded.shared, &here.settings);
        let made = &decoded.shared.made;
        let differs = |a: &str, b: &str| !a.is_empty() && !b.is_empty() && a != b;
        let mut skipped = decoded.skipped.clone();
        skipped.extend(plan.skipped);
        let fits = crate::share_fit::fits(
            &plan.lines,
            &here.facts,
            crate::platform::hdr_on(),
            &|key| {
                here.settings
                    .iter()
                    .find(|s| s.key == key && matches!(s.group, Group::Game | Group::Own))
                    .map(|s| s.now.clone())
                    .unwrap_or_default()
            },
        );
        let mods: Vec<Value> = decoded
            .shared
            .mods
            .iter()
            .map(|m| {
                let installed = here
                    .mods
                    .iter()
                    .find(|h| h.id == m.id || (!m.source.is_empty() && h.source == m.source));
                json!({
                    "id": m.id,
                    "version": m.version,
                    "source": m.source,
                    "installed": installed.map(|h| h.version.clone()),
                })
            })
            .collect();
        json!({
            "made": made,
            "here": here.made,
            "other_family": differs(&made.family, &here.made.family),
            "other_card": differs(&made.vendor, &here.made.vendor) || differs(&made.vram, &here.made.vram),
            "lines": plan.lines,
            "fits": fits,
            "card": { "gpu": here.facts.gpu, "vram_gb": here.facts.vram_gb },
            "same": plan.same,
            "skipped": skipped,
            "mods": mods,
            "cars": crate::dvr_cars::host_cars(
                self.dvr_port(repo).ok().flatten().as_ref(),
                &decoded.shared.cars,
            ),
            "mods_here": here.mods_here,
            "running": self.larp_game_running(repo),
            "undo": self.can_undo(repo, here),
            "applied": applied,
        })
    }

    pub(super) fn share_preview(&self, repo: &str, text: &str) -> Result<Value, String> {
        let mut decoded = match code::decode(text) {
            Ok(decoded) => decoded,
            Err(why) => return Ok(json!({ "refused": why })),
        };
        let here = self.share_here(repo)?;
        decoded.shared = code::for_launcher(decoded.shared, &here.made.launcher);
        Ok(self.share_view(repo, &decoded, &here, 0))
    }

    fn keep_shared(&self, repo: &str, dvr: bool, look: bool, here: &Here) -> Result<(), String> {
        let path = before_path(repo);
        let mut before: Before = std::fs::read_to_string(&path)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        let mut changed = false;
        if dvr && before.dvr.is_none() {
            let launch = self.saved.project_launch.get(&project_key(repo));
            before.dvr = Some(DvrBefore {
                graphics: launch.and_then(|l| l.graphics),
                switches: launch.and_then(|l| l.switches.clone()),
                script_options: launch.and_then(|l| l.script_options),
            });
            changed = true;
        }
        if look && before.look.is_none() {
            if let Some((dir, store)) = here.reshade.as_ref() {
                let state = crate::reshade::state(dir, store);
                before.look = Some(LookBefore {
                    look: state.look.to_owned(),
                    performance: Some(state.performance),
                    custom: crate::reshade::custom_values(dir).map(|values| {
                        values
                            .into_iter()
                            .map(|(id, v)| (id.to_owned(), v))
                            .collect()
                    }),
                });
                changed = true;
            }
        }
        if !changed {
            return Ok(());
        }
        let text = serde_json::to_string_pretty(&before).map_err(|e| e.to_string())?;
        crate::auto_tune::write_atomic(&path, &text).map_err(|e| e.to_string())
    }

    pub(super) fn restore_shared(&mut self, repo: &str) -> Result<bool, String> {
        let path = before_path(repo);
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
            Err(error) => return Err(error.to_string()),
        };
        let before: Before = serde_json::from_str(&text).unwrap_or_default();
        let restored = before.dvr.is_some() || before.look.is_some();
        if let Some(dvr) = before.dvr {
            let launch = self.launch_mut(repo);
            launch.graphics = dvr.graphics;
            launch.switches = dvr.switches;
            launch.script_options = dvr.script_options;
            self.tidy_launch(repo);
        }
        if let Some(look) = before.look {
            let place = self
                .project(repo)
                .ok()
                .and_then(|p| reshade_dir(&p).map(|dir| (dir, reshade_store(&p.repo))));
            if let Some((dir, store)) = place {
                if let Some(custom) = look.custom.as_ref() {
                    let values: Vec<(&str, f64)> =
                        custom.iter().map(|(id, v)| (id.as_str(), *v)).collect();
                    let _ = crate::reshade::set_custom(&dir, &store, &values);
                }
                if crate::reshade::LOOKS.contains(&look.look.as_str()) {
                    let _ = crate::reshade::set_look(&dir, &store, &look.look);
                }
                if let Some(performance) = look.performance {
                    let _ = crate::reshade::set_performance(&dir, &store, performance);
                }
            }
        }
        std::fs::remove_file(&path).map_err(|e| e.to_string())?;
        Ok(restored)
    }

    fn share_look(&mut self, repo: &str, here: &Here, lines: &[&Line]) -> Result<(), String> {
        if let Some(line) = lines.iter().find(|line| line.key == "performance") {
            self.reshade_performance(repo, line.to == "on")?;
        }
        let tune: Vec<(&'static str, f64)> = lines
            .iter()
            .filter(|line| line.key != "look" && line.key != "performance")
            .filter_map(|line| {
                let a = crate::reshade::ADJUSTS.iter().find(|a| a.id == line.key)?;
                Some((a.id, line.to.parse::<f64>().ok()?))
            })
            .collect();
        let look = lines.iter().find(|line| line.key == "look");
        if !tune.is_empty() || look.is_some_and(|line| line.to == "custom") {
            let mut values = here.tune.clone();
            for (id, value) in tune {
                match values.iter_mut().find(|(k, _)| *k == id) {
                    Some(slot) => slot.1 = value,
                    None => values.push((id, value)),
                }
            }
            return self.reshade_share(repo, "custom", Some(values));
        }
        match look {
            Some(line) => self.reshade_share(repo, &line.to, None),
            None => Ok(()),
        }
    }

    fn refuse_setting_changes(&self, repo: &str) -> Result<(), String> {
        refuse_while_job(self.job_running().0)?;
        if self.larp_game_running(repo) {
            return Err(msg!(
                "Close the game first: it rewrites its settings while it runs."
            ));
        }
        Ok(())
    }

    pub(super) fn share_apply(
        &mut self,
        repo: &str,
        text: &str,
        picked: &[String],
        mods: &[String],
    ) -> Result<Value, String> {
        self.refuse_setting_changes(repo)?;
        let mut decoded = match code::decode(text) {
            Ok(decoded) => decoded,
            Err(why) => return Ok(json!({ "refused": why })),
        };
        let here = self.share_here(repo)?;
        decoded.shared = code::for_launcher(decoded.shared, &here.made.launcher);
        let chosen: Vec<Line> = code::plan(&decoded.shared, &here.settings)
            .lines
            .into_iter()
            .filter(|line| picked.contains(&line.id))
            .collect();
        let installing = decoded.shared.mods.iter().any(|m| mods.contains(&m.id));
        if chosen.is_empty() && !installing {
            return Ok(self.share_view(repo, &decoded, &here, 0));
        }
        let setup = self.save_setup(repo, &here, "import", &decoded.shared.made.port, "")?;
        if !chosen.is_empty() {
            self.apply_lines(repo, &here, &chosen)?;
        }
        let here = self.share_here(repo)?;
        let mut view = self.share_view(repo, &decoded, &here, chosen.len());
        view["setup"] = json!(setup);
        Ok(view)
    }

    fn apply_lines(&mut self, repo: &str, here: &Here, chosen: &[Line]) -> Result<(), String> {
        let of = |group: Group| -> Vec<&Line> {
            chosen.iter().filter(|line| line.group == group).collect()
        };
        let launch_env = |line: &Line| {
            here.defs
                .iter()
                .find(|d| d.key == line.key && d.launch_only)
                .and_then(|d| d.env.clone())
                .filter(|env| !code::blocked(env))
        };
        let game = of(Group::Game);
        let env_lines: Vec<(String, String)> = game
            .iter()
            .filter_map(|line| launch_env(line).map(|env| (env, line.to.clone())))
            .collect();
        let file_lines: Vec<&Line> = game
            .into_iter()
            .filter(|line| {
                here.defs
                    .iter()
                    .any(|d| d.key == line.key && !d.launch_only)
            })
            .collect();
        let own_lines = of(Group::Own);
        let dvr_lines = of(Group::Dvr);
        let switch_lines = of(Group::Switches);
        let look_lines = of(Group::Look);
        let dvr_side = !dvr_lines.is_empty() || !switch_lines.is_empty() || !env_lines.is_empty();
        self.keep_shared(repo, dvr_side, !look_lines.is_empty(), here)?;
        if !look_lines.is_empty() && here.reshade.is_some() {
            self.share_look(repo, here, &look_lines)?;
        }
        if let Some(path) = here.path.as_deref().filter(|_| !file_lines.is_empty()) {
            let mut text = here.text.clone().unwrap_or_default();
            for line in &file_lines {
                text = crate::larp_settings::change_from(&text, &line.key, &line.to, &here.defs)
                    .map_err(|_| msg!("That is not a value larp offers for this setting."))?;
            }
            if here
                .exe
                .as_deref()
                .is_some_and(crate::larp_settings::reads_old_names)
            {
                text = crate::larp_settings::old_spelling(&text);
            }
            let saved = |error: std::io::Error| msg!("Could not save the game's settings: {error}");
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir).map_err(saved)?;
            }
            crate::auto_tune::keep_backup(path, here.text.as_deref()).map_err(saved)?;
            crate::larp_settings::write(path, &text).map_err(saved)?;
            for line in &file_lines {
                crate::auto_tune::mark_mine(path, &line.key);
            }
        }
        if let Some(own) = here.own.as_ref().filter(|_| !own_lines.is_empty()) {
            own.keep_backup().map_err(|e| e.to_string())?;
            for line in &own_lines {
                own.save(&line.key, &line.to)?;
            }
        }
        if !dvr_lines.is_empty() {
            let mut graphics = self.saved.graphics_for(repo);
            for line in &dvr_lines {
                set_dvr(&mut graphics, &line.key, &line.to);
            }
            self.launch_mut(repo).graphics = Some(graphics);
            self.tidy_launch(repo);
        }
        if !env_lines.is_empty() || !switch_lines.is_empty() {
            let global = self.saved.extra_env.clone();
            let mut current = self
                .saved
                .project_launch
                .get(&project_key(repo))
                .and_then(|launch| launch.switches.clone());
            for (env, value) in &env_lines {
                let effective = current.clone().unwrap_or_else(|| global.clone());
                current = Some(crate::larp_settings::with_switch(&effective, env, value));
            }
            let prefix = self
                .project(repo)
                .ok()
                .as_ref()
                .and_then(dev_program)
                .and_then(|exe| crate::launch_profile::for_program(&exe))
                .map_or("LARP_", |profile| profile.prefix);
            for line in &switch_lines {
                if let Some(s) = code::port_switch_for(&line.key, prefix) {
                    current =
                        code::port_switches_value(current.as_deref(), &global, s, line.to == "on");
                }
            }
            let launch = self.launch_mut(repo);
            if current.is_none() {
                launch.script_options = None;
            }
            launch.switches = current;
            self.tidy_launch(repo);
        }
        Ok(())
    }

    fn save_setup(
        &self,
        repo: &str,
        here: &Here,
        kind: &str,
        from: &str,
        name: &str,
    ) -> Result<String, String> {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default();
        let dir = setups_dir(repo);
        let mut stamp = now.as_millis();
        while dir.join(format!("{stamp}.json")).exists() {
            stamp += 1;
        }
        let setup = Setup {
            id: stamp.to_string(),
            kind: kind.to_owned(),
            from: if kind == "switch" {
                setup_name(from)
            } else {
                code::port_name(from)
            },
            name: setup_name(name),
            at: now.as_secs(),
            shared: code::export(here.made.clone(), &here.settings, here.mods.clone()),
            added: Vec::new(),
        };
        write_setup(repo, &setup)?;
        for old in setups(repo)
            .into_iter()
            .filter(|setup| setup.name.is_empty())
            .skip(MAX_SETUPS)
        {
            let _ = std::fs::remove_file(dir.join(format!("{}.json", old.id)));
        }
        Ok(setup.id)
    }

    pub(super) fn share_setups(&self, repo: &str) -> Value {
        let here = self.share_here(repo).ok();
        json!(setups(repo)
            .iter()
            .map(|setup| setup_view(setup, here.as_ref()))
            .collect::<Vec<_>>())
    }

    pub(super) fn share_setup_save(&self, repo: &str, name: &str) -> Result<Value, String> {
        let here = self.share_here(repo)?;
        self.save_setup(repo, &here, "mine", "", name)?;
        Ok(self.share_setups(repo))
    }

    pub(super) fn share_setup_name(
        &self,
        repo: &str,
        id: &str,
        name: &str,
    ) -> Result<Value, String> {
        if let Some(mut setup) = read_setup(repo, id) {
            setup.name = setup_name(name);
            write_setup(repo, &setup)?;
        }
        Ok(self.share_setups(repo))
    }

    pub(super) fn share_setup_delete(&self, repo: &str, id: &str) -> Result<Value, String> {
        if setup_id(id) {
            match std::fs::remove_file(setups_dir(repo).join(format!("{id}.json"))) {
                Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                    return Err(error.to_string())
                }
                _ => {}
            }
        }
        Ok(self.share_setups(repo))
    }

    pub(super) fn share_setup_added(
        &self,
        repo: &str,
        id: &str,
        added: &str,
    ) -> Result<(), String> {
        let Some(mut setup) = read_setup(repo, id) else {
            return Ok(());
        };
        if code::mod_id(added)
            && !code::blocked(added)
            && setup.added.len() < MAX_ADDED
            && !setup.added.iter().any(|a| a == added)
        {
            setup.added.push(added.to_owned());
            write_setup(repo, &setup)?;
        }
        Ok(())
    }

    pub(super) fn share_restore(&mut self, repo: &str, id: &str) -> Result<Value, String> {
        self.refuse_setting_changes(repo)?;
        let Some(setup) = read_setup(repo, id) else {
            return Ok(json!({ "refused": code::Refused::Damaged }));
        };
        let here = self.share_here(repo)?;
        if !setups(repo).iter().any(|kept| is_on(kept, &here)) {
            self.save_setup(repo, &here, "switch", &setup.name, "")?;
        }
        let lines = code::plan(&setup.shared, &here.settings).lines;
        if !lines.is_empty() {
            self.apply_lines(repo, &here, &lines)?;
        }
        let mut removed: Vec<String> = Vec::new();
        let mut failed: Vec<Value> = Vec::new();
        let mut offers: Vec<Value> = Vec::new();
        if let Some(port) = self.dvr_port(repo)? {
            let key = port.key();
            let now: Vec<(String, String, bool, bool)> =
                crate::dvr_mod_engine::library(Some(&port))
                    .mods
                    .into_iter()
                    .filter_map(|m| {
                        let installed = m.installed?;
                        let found = installed.tag == "found";
                        Some((m.id, version_of(&installed), installed.off, found))
                    })
                    .collect();
            let has = |id: &str| now.iter().find(|n| n.0 == id);
            for added in setup.added.iter().rev() {
                if setup.shared.mods.iter().any(|m| &m.id == added)
                    || has(added).is_none_or(|n| n.3)
                {
                    continue;
                }
                match crate::dvr_mod_engine::uninstall(added, &port) {
                    Ok(()) => removed.push(added.clone()),
                    Err(error) => failed.push(json!({ "id": added, "error": error })),
                }
            }
            for m in &setup.shared.mods {
                match has(&m.id) {
                    Some((_, version, off, false)) => {
                        if *off != m.off {
                            if let Err(error) = crate::dvr_mod_engine::set_on(&m.id, &port, !m.off)
                            {
                                failed.push(json!({ "id": m.id, "error": error }));
                            }
                        }
                        if !m.version.is_empty() && *version != m.version {
                            let previous = crate::dvr_mod_engine::previous_version(&key, &m.id)
                                .is_some_and(|v| v == m.version);
                            offers.push(json!({
                                "id": m.id,
                                "version": m.version,
                                "source": m.source,
                                "have": version,
                                "previous": previous,
                            }));
                        }
                    }
                    Some(_) => {}
                    None => offers.push(json!({
                        "id": m.id,
                        "version": m.version,
                        "source": m.source,
                        "have": null,
                        "previous": false,
                    })),
                }
            }
        }
        Ok(json!({
            "applied": lines.len(),
            "removed": removed,
            "failed": failed,
            "offers": offers,
        }))
    }

    pub(super) fn share_mod_back(&mut self, repo: &str, id: &str) -> Result<Value, String> {
        self.refuse_setting_changes(repo)?;
        if !code::mod_id(id) {
            return Ok(json!({ "failed": "rollback" }));
        }
        let Some(port) = self.dvr_port(repo)? else {
            return Ok(json!({ "failed": "port" }));
        };
        Ok(match crate::dvr_mod_engine::rollback(id, &port) {
            Ok(()) => json!({ "done": true }),
            Err(error) => json!({ "failed": error }),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dvr_choices_read_back_what_they_write() {
        let mut g = Saved::default().default_graphics();
        g.series_s = false;
        g.runtime.frame_rate = Some(40);
        g.runtime.dlss_model = Some(crate::launch_profile::DlssModel::K);
        g.runtime.smooth_shaders = true;
        g.render_scale = 0.75;
        g.output = OutputResolution::P1440;
        g.memory = MemorySaver::VeryLight;
        g.bright_shadows = true;
        for larp in [true, false] {
            let read = dvr_settings(&g, larp, None);
            let mut written = Saved::default().default_graphics();
            for s in &read {
                assert!(s.choices.pick(&s.now).is_some(), "{} {}", s.key, s.now);
                set_dvr(&mut written, &s.key, &s.now);
            }
            assert_eq!(dvr_settings(&written, larp, None), read);
        }
        let mut odd = g;
        set_dvr(&mut odd, "frame_rate", "default");
        set_dvr(&mut odd, "dlss_model", "default");
        set_dvr(&mut odd, "render_scale", "9");
        assert_eq!(odd.runtime.frame_rate, None);
        assert_eq!(odd.runtime.dlss_model, None);
        assert_eq!(odd.render_scale, 1.0);
    }

    #[test]
    fn a_frame_rate_is_shown_only_when_these_settings_made_it() {
        const TEXT: &str = "[picture]\r\nupscaler = dlss\r\nupscaler_mode = balanced\r\ntexture_detail = 1 level down\r\nframe_generation = 2x\r\n";
        let played = |text: &str| crate::perf_check::Session {
            at: 1_000,
            counts: true,
            stats: Some(crate::perf_check::Stats {
                secs: 600,
                median: 61.4,
                ..Default::default()
            }),
            frames: Some(crate::frame_causes::frames(crate::frame_causes::Sources {
                settings: Some(text),
                observed: None,
                env: &[],
                caps: vec![30, 60],
                fps: Some(61.4),
                low: None,
                minutes: None,
                memory: None,
                card_gb: None,
                waits: 0,
                moved: false,
            })),
            ..Default::default()
        };
        assert_eq!(
            measured_now(&played(TEXT), Some(TEXT), Some(1_650)),
            Some(61.4)
        );
        assert_eq!(measured_now(&played(TEXT), Some(TEXT), Some(9_000)), None);
        for (from, to) in [
            ("balanced", "quality"),
            ("2x", "off"),
            ("1 level", "2 levels"),
        ] {
            let now = TEXT.replace(from, to);
            assert_eq!(measured_now(&played(TEXT), Some(&now), None), None, "{to}");
        }
        let mut moved = played(TEXT);
        moved.settings_moved = true;
        assert_eq!(measured_now(&moved, Some(TEXT), None), None);
        let mut brief = played(TEXT);
        brief.counts = false;
        assert_eq!(measured_now(&brief, Some(TEXT), None), None);
    }

    #[test]
    fn a_dropped_file_is_a_picture_or_a_code_and_never_too_big() {
        let dir = std::env::temp_dir().join(format!("dvr-share-read-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let read = |name: &str, bytes: &[u8]| {
            let path = dir.join(name);
            std::fs::write(&path, bytes).unwrap();
            read_code_file(path.to_str().unwrap()).unwrap()
        };
        assert_eq!(read("a.PNG", b"\x89PNG")["picture"], json!("iVBORw"));
        assert_eq!(
            read("a.dvrsettings", b"\xef\xbb\xbfDVR2.X\r\n")["code"],
            json!("DVR2.X")
        );
        assert_eq!(read("b.txt", &[0xff, 0xfe])["refused"], json!("not_code"));
        assert_eq!(
            read("c.txt", &vec![b'A'; code::MAX_CODE + 1])["refused"],
            json!("too_big")
        );
        assert!(read_code_file(dir.join("none.txt").to_str().unwrap()).is_err());
        let out = dir.join("mine");
        let saved = save_code_file(out.to_str().unwrap(), json!({ "code": "DVR2.X" }));
        assert_eq!(saved.unwrap(), Value::Null);
        let text = std::fs::read_to_string(dir.join("mine.dvrsettings")).unwrap();
        assert_eq!(text, "DVR2.X\n");
        let refused = json!({ "refused": "too_big" });
        let answer = save_code_file(dir.join("no").to_str().unwrap(), refused.clone());
        assert_eq!(answer.unwrap(), refused);
        assert!(!dir.join("no.dvrsettings").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[cfg(windows)]
    const REPO: &str = "larpcity/larp";
    #[cfg(windows)]
    const MINE: &str = "[picture]\r\nresolution = 1920x1080\r\ntaa = 1\r\n";

    #[cfg(windows)]
    fn larp_app(root: &Path) -> (App, PathBuf) {
        std::env::set_var("LOCALAPPDATA", root.join("Local"));
        std::env::set_var("APPDATA", root.join("Roaming"));
        crate::launcher::set_install_dir(root.join("workspace").to_str().unwrap());
        let installed = target_dir(REPO);
        std::fs::create_dir_all(&installed).unwrap();
        std::fs::write(
            installed.join("larp.exe"),
            b"MZ resolution taa upscaler_mode LARP_VSYNC LARP_RT",
        )
        .unwrap();
        record_rust_install(
            REPO,
            &RustInstall {
                executable: Some(PathBuf::from("larp.exe")),
                victory: true,
            },
        )
        .unwrap();
        let project = Project {
            name: "LarpCity".into(),
            repo: REPO.into(),
            ..test_project()
        };
        let app = App::without_background(
            crate::notify::Ctx::new(|| {}),
            Saved {
                custom: vec![project],
                ..Saved::default()
            },
        );
        let settings = app.larp_settings_file(REPO).unwrap();
        std::fs::create_dir_all(settings.parent().unwrap()).unwrap();
        std::fs::write(&settings, MINE).unwrap();
        (app, settings)
    }

    #[cfg(windows)]
    const ALL: Parts = Parts {
        game: true,
        dvr: true,
        look: true,
    };

    #[cfg(windows)]
    fn friends_code(app: &App, console: bool) -> String {
        let text = app.share_export(REPO, ALL, &[], &[], None, "").unwrap()["code"]
            .as_str()
            .unwrap()
            .to_owned();
        let mut friend = code::decode(&text).unwrap().shared;
        let mut put = |group: Group, key: &str, value: &str| {
            friend
                .values
                .entry(group)
                .or_default()
                .insert(key.to_owned(), value.to_owned());
        };
        put(Group::Game, "resolution", "2560x1440");
        put(Group::Game, "taa", "2");
        put(Group::Game, "upscaler_mode", "C:\\evil.exe");
        put(Group::Dvr, "frame_rate", "40");
        put(
            Group::Dvr,
            "console",
            if console { "series-x" } else { "series-s" },
        );
        put(Group::Switches, "vsync", "on");
        put(Group::Own, "unlock_dlc", "on");
        friend.made.vendor = "intel".into();
        friend.made.port = "Vodka".into();
        code::encode(&friend).unwrap()
    }

    #[cfg(windows)]
    fn line_ids(view: &Value) -> Vec<String> {
        view["lines"]
            .as_array()
            .unwrap()
            .iter()
            .map(|l| l["id"].as_str().unwrap().to_owned())
            .collect()
    }

    #[cfg(windows)]
    fn values(app: &App) -> Vec<(Group, String, String)> {
        app.share_here(REPO)
            .unwrap()
            .settings
            .into_iter()
            .map(|s| (s.group, s.key, s.now))
            .collect()
    }

    #[cfg(windows)]
    #[test]
    fn a_friends_settings_apply_and_undo_brings_mine_back() {
        let Some(root) = crate::launcher::parallel_install_tests::in_own_process(
            "DVR_TEST_SHARE_ROOT",
            "launcher::actions::share::tests::a_friends_settings_apply_and_undo_brings_mine_back",
        ) else {
            return;
        };
        let (mut app, settings) = larp_app(&root);
        let graphics = app.saved.graphics_for(REPO);

        let exported = app.share_export(REPO, ALL, &[], &[], None, "").unwrap();
        let text = exported["code"].as_str().unwrap().to_owned();
        assert_eq!(exported["parts"]["game"], json!(4), "{exported}");
        let same = app.share_preview(REPO, &text).unwrap();
        assert_eq!(same["lines"], json!([]), "{same}");
        assert!(same["same"].as_u64().unwrap() >= 6, "{same}");
        assert_eq!(same["undo"], json!(false));
        let only_game = app
            .share_export(
                REPO,
                Parts {
                    game: true,
                    dvr: false,
                    look: false,
                },
                &[],
                &[],
                None,
                "",
            )
            .unwrap();
        assert_eq!(only_game["settings"], json!(4), "{only_game}");
        let aimed = app
            .share_export(REPO, ALL, &[], &[], None, "performance")
            .unwrap();
        let sent = aimed["code"].as_str().unwrap();
        assert!(sent.len() < 60, "{sent}");
        assert_eq!(aimed["made"]["goal"], json!("performance"));
        assert_eq!(aimed["fps"], Value::Null);
        assert_eq!(
            aimed["shown"],
            json!([
                { "group": "game", "key": "resolution", "value": "1920x1080" },
                { "group": "game", "key": "taa", "value": "1" },
                { "group": "dvr", "key": "console", "value": "series-x" }
            ])
        );
        let read = app.share_preview(REPO, sent).unwrap();
        assert_eq!(read["made"]["goal"], json!("performance"));
        assert_eq!(read["lines"], json!([]), "{read}");
        assert_eq!(read["skipped"], json!([]), "{read}");

        let theirs = friends_code(&app, graphics.series_s);
        let preview = app.share_preview(REPO, &theirs).unwrap();
        let ids = line_ids(&preview);
        assert_eq!(
            ids,
            [
                "dvr.console",
                "dvr.frame_rate",
                "game.resolution",
                "game.taa",
                "switches.vsync"
            ],
            "{preview}"
        );
        let skipped = preview["skipped"].to_string();
        assert!(
            skipped.contains("own.unlock_dlc") && skipped.contains("blocked"),
            "{skipped}"
        );
        assert!(skipped.contains("game.upscaler_mode"), "{skipped}");
        if preview["here"]["vendor"] != json!("") {
            assert_eq!(preview["other_card"], json!(true));
        }
        assert_eq!(preview["other_family"], json!(false));

        let picked: Vec<String> = ids.into_iter().filter(|id| id != "dvr.console").collect();
        let after = app.share_apply(REPO, &theirs, &picked, &[]).unwrap();
        assert_eq!(after["applied"], json!(4), "{after}");
        assert_eq!(after["undo"], json!(true));
        assert!(after["setup"].is_string());
        assert_eq!(line_ids(&after), ["dvr.console"]);
        let written = std::fs::read_to_string(&settings).unwrap();
        assert!(written.contains("resolution = 2560x1440\r\n"), "{written}");
        assert!(written.contains("taa = 2\r\n"), "{written}");
        let now = app.saved.graphics_for(REPO);
        assert_eq!(now.runtime.frame_rate, Some(40));
        assert_eq!(now.series_s, graphics.series_s);
        assert!(app.effective_switches(REPO).contains("LARP_VSYNC=1"));
        let auto = app.auto_tune_view(REPO, false).unwrap();
        assert_eq!(auto["undo"], json!(true));

        app.undo_settings(REPO).unwrap();
        assert_eq!(std::fs::read_to_string(&settings).unwrap(), MINE);
        assert!(app.saved.graphics_for(REPO) == graphics);
        assert!(!app.effective_switches(REPO).contains("LARP_VSYNC"));
        assert!(!kept(REPO));
        assert!(app.undo_settings(REPO).is_err());
        assert_eq!(
            app.share_preview(REPO, "hello")
                .unwrap()
                .get("refused")
                .cloned(),
            Some(json!("not_code"))
        );
    }

    #[cfg(windows)]
    #[test]
    fn named_setups_switch_and_keep_what_was_not_saved() {
        let Some(root) = crate::launcher::parallel_install_tests::in_own_process(
            "DVR_TEST_SHARE_SETS_ROOT",
            "launcher::actions::share::tests::named_setups_switch_and_keep_what_was_not_saved",
        ) else {
            return;
        };
        let (mut app, _) = larp_app(&root);
        let first = values(&app);
        let list = app.share_setup_save(REPO, "  Calm \n nights ").unwrap();
        assert_eq!(list[0]["name"], json!("Calm nights"));
        assert_eq!(list[0]["on"], json!(true));
        let calm = list[0]["id"].as_str().unwrap().to_owned();
        let theirs = friends_code(&app, app.saved.graphics_for(REPO).series_s);
        let ids = line_ids(&app.share_preview(REPO, &theirs).unwrap());
        app.share_apply(REPO, &theirs, &ids, &[]).unwrap();
        let second = values(&app);
        assert_ne!(first, second);
        let named = |app: &App, name: &str| {
            app.share_setups(REPO)
                .as_array()
                .unwrap()
                .iter()
                .find(|s| s["name"] == json!(name))
                .cloned()
        };
        assert_eq!(named(&app, "Calm nights").unwrap()["on"], json!(false));
        app.share_restore(REPO, &calm).unwrap();
        assert_eq!(values(&app), first);
        assert_eq!(named(&app, "Calm nights").unwrap()["on"], json!(true));
        let kept = app.share_setups(REPO);
        let unsaved = kept
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["kind"] == json!("switch"))
            .unwrap()
            .clone();
        assert_eq!(unsaved["from"], json!("Calm nights"));
        let unsaved = unsaved["id"].as_str().unwrap().to_owned();
        let count = kept.as_array().unwrap().len();
        app.share_restore(REPO, &unsaved).unwrap();
        assert_eq!(values(&app), second);
        assert_eq!(app.share_setups(REPO).as_array().unwrap().len(), count);
        app.share_setup_name(REPO, &unsaved, "Fast").unwrap();
        assert_eq!(named(&app, "Fast").unwrap()["on"], json!(true));
        for _ in 0..MAX_SETUPS + 3 {
            app.share_setup_save(REPO, "").unwrap();
        }
        assert!(named(&app, "Fast").is_some() && named(&app, "Calm nights").is_some());
    }

    #[test]
    fn a_saved_setup_comes_back_after_an_import() {
        let Some(root) = crate::launcher::parallel_install_tests::in_own_process(
            "DVR_TEST_SHARE_SETUP_ROOT",
            "launcher::actions::share::tests::a_saved_setup_comes_back_after_an_import",
        ) else {
            return;
        };
        let (mut app, settings) = larp_app(&root);
        let port = app.dvr_port(REPO).unwrap().unwrap();
        let key = port.key();
        let folder = target_dir(REPO).join("mods");
        std::fs::create_dir_all(&folder).unwrap();
        let fake = |id: &str, off: bool| {
            let file = folder.join(format!("{id}.asi"));
            std::fs::write(&file, b"MZ").unwrap();
            let installed: crate::dvr_mod_install::Installed = serde_json::from_value(json!({
                "id": id,
                "tag": "v1",
                "sha256": "",
                "verified": false,
                "family": "larp",
                "files": [file],
                "backups": [],
                "tool": null,
                "version": "1.0",
                "source": format!("github.com/someone/{id}"),
            }))
            .unwrap();
            crate::dvr_mod_install::save(&key, installed).unwrap();
            if off {
                crate::dvr_mod_engine::set_on(id, &port, false).unwrap();
            }
        };
        let state =
            |id: &str| crate::dvr_mod_install::read_manifest(&key, id).map(|m| (m.off, m.version));
        fake("lib-a", false);
        fake("lib-b", true);
        let before = values(&app);
        let graphics = app.saved.graphics_for(REPO);

        let theirs = friends_code(&app, graphics.series_s);
        let ids = line_ids(&app.share_preview(REPO, &theirs).unwrap());
        let after = app
            .share_apply(REPO, &theirs, &ids, &["lib-c".to_owned()])
            .unwrap();
        let setup = after["setup"].as_str().unwrap().to_owned();
        assert_ne!(values(&app), before);
        fake("lib-c", false);
        app.share_setup_added(REPO, &setup, "lib-c").unwrap();
        app.share_setup_added(REPO, &setup, "../../evil").unwrap();
        fake("lib-d", false);
        crate::dvr_mod_engine::set_on("lib-a", &port, false).unwrap();
        crate::dvr_mod_engine::set_on("lib-b", &port, true).unwrap();

        let listed = app.share_setups(REPO);
        assert_eq!(listed.as_array().unwrap().len(), 1, "{listed}");
        assert_eq!(listed[0]["kind"], json!("import"));
        assert_eq!(listed[0]["from"], json!("Vodka"));
        assert_eq!(listed[0]["mods"], json!(2));

        let restored = app.share_restore(REPO, &setup).unwrap();
        assert_eq!(restored["removed"], json!(["lib-c"]), "{restored}");
        assert_eq!(restored["failed"], json!([]), "{restored}");
        assert_eq!(restored["offers"], json!([]), "{restored}");
        assert_eq!(values(&app), before);
        assert_eq!(
            app.saved.graphics_for(REPO).runtime.frame_rate,
            graphics.runtime.frame_rate
        );
        assert!(!app.effective_switches(REPO).contains("LARP_VSYNC"));
        let written = std::fs::read_to_string(&settings).unwrap();
        assert!(written.contains("resolution = 1920x1080"), "{written}");
        assert_eq!(state("lib-a"), Some((false, Some("1.0".to_owned()))));
        assert_eq!(state("lib-b"), Some((true, Some("1.0".to_owned()))));
        assert_eq!(state("lib-c"), None);
        assert!(!folder.join("lib-c.asi").exists());
        assert!(state("lib-d").is_some());

        let listed = app.share_setup_save(REPO, "").unwrap();
        assert_eq!(listed.as_array().unwrap().len(), 3);
        assert_eq!(listed[0]["kind"], json!("mine"));
        let mine = listed[0]["id"].as_str().unwrap().to_owned();
        let from_setup = app
            .share_export(REPO, ALL, &["lib-a".to_owned()], &[], Some(&setup), "")
            .unwrap();
        let shared = code::decode(from_setup["code"].as_str().unwrap())
            .unwrap()
            .shared;
        assert_eq!(shared.mods.len(), 1);
        assert_eq!(shared.mods[0].id, "lib-a");
        assert_eq!(shared.values[&Group::Game]["resolution"], "1920x1080");
        assert_eq!(
            app.share_export(REPO, ALL, &[], &[], Some("../x"), "")
                .unwrap()["refused"],
            json!("damaged")
        );
        let listed = app.share_setup_delete(REPO, &setup).unwrap();
        assert_eq!(listed.as_array().unwrap().len(), 2);
        assert_eq!(listed[0]["id"], json!(mine));
        let file = setups_dir(REPO).join(format!("{mine}.json"));
        let mut tampered: Value =
            serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        tampered["own"] = json!({ "unlock_dlc": "on" });
        tampered["kind"] = json!("hacked");
        std::fs::write(&file, tampered.to_string()).unwrap();
        assert_eq!(app.share_setups(REPO).as_array().unwrap().len(), 1);
        let _ = std::fs::remove_dir_all(crate::dvr_mod_install::store());
    }
}
