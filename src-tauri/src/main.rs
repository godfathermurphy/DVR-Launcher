#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#[macro_use]
mod i18n;
mod achievements;
mod activity_api;
mod addons;
mod agent_runner;
mod arabic;
mod auto_tune;
mod backgrounds;
mod bench;
mod brand;
mod build_activity;
mod build_zip;
mod car_notes;
mod cli;
mod console_pro;
mod controller_keys;
mod controls_preset;
mod cpu_profile;
mod dev_kit;
mod dev_run;
mod dev_tools;
mod diagnose;
mod discord;
mod dlss_nr;
mod download;
mod downloads;
mod dvr_car_menu;
mod dvr_cars;
mod dvr_kits;
mod dvr_mod_engine;
mod dvr_mod_install;
mod dvr_mod_own;
mod dvr_mod_recipes;
mod dvr_mod_route;
mod dvr_mods;
mod dvr_runtimes;
mod dvr_translation;
mod elevation;
mod elsewhere;
mod elsewhere_profiles;
mod env_preset;
mod fast_start;
mod find_builds;
mod found_update;
mod frame_causes;
mod fullscreen;
mod git_locks;
mod github;
mod github_web;
mod goals;
mod harness;
mod homes;
mod housekeeping;
mod ingame_bar;
mod job_log;
mod kept_versions;
mod known_problems;
mod larp_package;
mod larp_schema;
mod larp_settings;
mod launch_profile;
mod launcher;
mod leaderboard;
mod live_stats;
mod log_keep;
mod mandy_settings;
mod menu_keys;
mod mod_config;
mod mod_details;
mod mods;
mod native_engine;
mod net;
mod notify;
mod nv_cache;
mod nv_heap;
mod online;
mod own_launcher;
mod pad_bridge;
mod patches;
mod pc_checks;
mod perf_check;
mod perf_test;
mod places;
mod platform;
mod play_stats;
mod port_settings;
mod portwatch;
mod previous;
mod progress;
mod proton;
mod proxy;
mod quit_hotkey;
mod ready_update;
mod release;
mod report;
mod reshade;
mod runner;
mod runtime_deps;
mod rust_project;
mod safe_play;
mod save_fs;
mod save_ops;
mod save_store;
mod save_transfer;
mod save_wgs;
mod save_zip;
mod saves;
mod script_preset;
mod session_record;
mod settings_store;
mod shader_cache;
mod shadow_files;
mod share_code;
mod share_fit;
mod share_settings;
mod splash;
mod start_hold;
mod start_warm;
mod steady;
mod storage;
mod stories;
mod story_saves;
mod streamline;
mod switch_guide;
mod system;
mod telemetry;
mod tequila_native;
mod tools;
mod tray;
mod update_notes;
mod update_screen;
mod updater;
mod versions;
mod vice_mods;
mod vicemods_bridge;
mod vicemods_feed;
mod vicemods_status;
mod virage;
mod vodka_settings;
mod webview_guard;
mod whiskey;
mod win_vault;

pub(crate) use launcher::{default_workspace, hide_window};
use launcher::{Action, App};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use tauri::{Emitter, Manager};

struct Shared {
    app: Mutex<App>,
    written: Mutex<String>,
}

impl Shared {
    fn app(&self) -> std::sync::MutexGuard<'_, App> {
        self.app
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn persist(&self, app: &App) {
        settings_store::save(
            &app.saved,
            &mut self
                .written
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner),
        );
    }
}

async fn off_window<T: Send + 'static>(
    handle: tauri::AppHandle,
    work: impl FnOnce(&Shared, &tauri::AppHandle) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = handle.state::<Shared>();
        work(&state, &handle)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
async fn snapshot(handle: tauri::AppHandle) -> Result<launcher::Snapshot, String> {
    off_window(handle, |state, _| {
        let mut app = state.app();
        let snapshot = app.snapshot();
        state.persist(&app);
        Ok(snapshot)
    })
    .await
}

#[tauri::command]
async fn act(action: Action, handle: tauri::AppHandle) -> Result<serde_json::Value, String> {
    if let Action::BenchSend { repo, at, note } = &action {
        let (repo, at, note) = (repo.clone(), *at, note.clone());
        return off_window(handle, move |state, _| {
            let payload = state.app().bench_payload(&repo, at)?;
            bench::send_to_team(&payload, &note)?;
            Ok(serde_json::Value::Bool(true))
        })
        .await;
    }
    if matches!(action, Action::PcChecks) {
        return off_window(handle, |state, _| {
            let (driver, card, port) = {
                let app = state.app();
                let driver = app.nvidia_driver();
                let card = if driver.is_none() {
                    app.main_card_driver()
                } else {
                    None
                };
                let port = card.as_ref().and_then(|_| app.old_driver_port());
                (driver, card, port)
            };
            let checks = pc_checks::checks(
                driver.as_deref(),
                card.as_ref().map(|(vendor, version)| pc_checks::Card {
                    vendor: *vendor,
                    driver: version,
                }),
                port.as_deref(),
                dvr_runtimes::hags_on(),
                &pc_checks::processes(),
            );
            let mut checks = checks;
            let ram = state.app().ram_gb();
            let room = pc_checks::Room::here(ram, &state.app().room_dir());
            checks.extend(pc_checks::room(&room));
            serde_json::to_value(checks).map_err(|e| e.to_string())
        })
        .await;
    }
    if let Action::Places { repo } = &action {
        let repo = repo.clone();
        return off_window(handle, move |state, _| {
            let ask = state.app().places_ask(repo.as_deref())?;
            serde_json::to_value(ask.view()).map_err(|error| error.to_string())
        })
        .await;
    }
    if matches!(action, Action::NvCache) {
        return off_window(handle, |state, _| {
            let ask = state.app().nv_cache_ask();
            serde_json::to_value(ask.and_then(launcher::nv_move::NvAsk::view))
                .map_err(|error| error.to_string())
        })
        .await;
    }
    if matches!(action, Action::StorageScan) {
        return off_window(handle, |state, _| {
            let ask = state.app().storage_ask();
            serde_json::to_value(ask.view()).map_err(|error| error.to_string())
        })
        .await;
    }
    if let Action::FrameTools { repo } = &action {
        let repo = repo.clone();
        return off_window(handle, move |state, _| {
            let ask = state.app().frame_tools_ask(&repo);
            let tools = ask.and_then(|(exe, env)| mandy_settings::frame_tools(&exe, &env));
            serde_json::to_value(tools).map_err(|error| error.to_string())
        })
        .await;
    }
    if let Action::BenchmarkView { repo } = &action {
        let repo = repo.clone();
        return off_window(handle, move |state, _| {
            let ask = state.app().benchmark_ask(&repo)?;
            serde_json::to_value(ask.view()).map_err(|error| error.to_string())
        })
        .await;
    }
    if let Action::PcFix { id } = &action {
        let id = id.clone();
        return off_window(handle, move |_, _| {
            pc_checks::fix(&id)
                .map(|()| serde_json::Value::Bool(true))
                .map_err(|error| i18n::localize(&error))
        })
        .await;
    }
    if matches!(action, Action::ViceModsVaultFree) {
        return off_window(handle, |_, _| {
            win_vault::free_old_tokens()
                .and_then(|freed| serde_json::to_value(freed).map_err(|error| error.to_string()))
                .map_err(|error| i18n::localize(&error))
        })
        .await;
    }
    if let Action::StorySaveGet { file } = &action {
        let file = file.clone();
        return off_window(handle, move |_, _| {
            story_saves::fetch(&file, &launcher::workspace())
                .map(serde_json::Value::String)
                .map_err(|error| i18n::localize(&format!("Could not add the save: {error}")))
        })
        .await;
    }
    if matches!(action, Action::StorySaves) {
        return off_window(handle, |_, _| {
            let list = story_saves::list().map_err(|error| format!("Could not read the save list: {error}"))?;
            Ok(serde_json::json!({
                "source": story_saves::SOURCE,
                "page": story_saves::PAGE,
                "saves": list.iter().map(|(file, name)| serde_json::json!({ "file": file, "name": name })).collect::<Vec<_>>(),
            }))
        })
        .await;
    }
    if matches!(action, Action::DvrRuntimes) {
        return off_window(handle, |_, _| {
            serde_json::to_value(dvr_runtimes::report()).map_err(|e| e.to_string())
        })
        .await;
    }
    if let Action::CacheOffer { repo } = &action {
        let repo = repo.clone();
        return off_window(handle, move |state, _| {
            let plan = state
                .app()
                .cache_plan(&repo)
                .map_err(|error| i18n::localize(&error))?;
            let offer = plan.measure().map_err(|error| i18n::localize(&error))?;
            serde_json::to_value(offer).map_err(|e| e.to_string())
        })
        .await;
    }
    if let Action::DvrModUpdates { repo, force } = &action {
        let (repo, force) = (repo.clone(), *force);
        return off_window(handle, move |state, _| {
            let port = state
                .app()
                .dvr_port(&repo)?
                .ok_or_else(|| "This port does not load mods.".to_string())?;
            let found = dvr_mod_engine::check_updates(&port, force);
            look_for_mod_updates(state);
            serde_json::to_value(found).map_err(|e| e.to_string())
        })
        .await;
    }
    off_window(handle, move |state, handle| act_now(action, state, handle)).await
}

fn look_for_mod_updates(state: &Shared) {
    let (ports, slot, ctx) = {
        let app = state.app();
        (app.modded_ports(), app.mod_updates_slot(), app.ctx.clone())
    };
    if ports.is_empty() {
        return;
    }
    let found = launcher::mod_updates::look(&ports);
    let mut known = slot.lock().unwrap();
    if *known != found {
        *known = found;
        ctx.request_repaint();
    }
}

fn act_now(
    action: Action,
    state: &Shared,
    handle: &tauri::AppHandle,
) -> Result<serde_json::Value, String> {
    let mut app = state.app();
    let outcome = app.act(action);
    state.persist(&app);
    match outcome.map_err(|error| i18n::localize(&error))? {
        launcher::Outcome::Value(value) => Ok(value),
        launcher::Outcome::Exit => {
            update_screen::QUITTING.store(true, std::sync::atomic::Ordering::Relaxed);
            handle.exit(0);
            Ok(serde_json::Value::Null)
        }
        launcher::Outcome::OpenUpdateScreen => {
            update_screen::open(handle).map_err(|error| error.to_string())?;
            Ok(serde_json::Value::Null)
        }
        launcher::Outcome::CloseUpdateScreen => {
            update_screen::close(handle);
            Ok(serde_json::Value::Null)
        }
    }
}

#[tauri::command]
async fn log(
    from: usize,
    repo: Option<String>,
    handle: tauri::AppHandle,
) -> Result<launcher::LogView, String> {
    off_window(handle, move |state, _| {
        Ok(state.app().project_log_from(repo.as_deref(), from))
    })
    .await
}

#[tauri::command]
fn agent_events(from: usize) -> agent_runner::EventsView {
    agent_runner::events_from(from)
}

#[tauri::command]
async fn probe_link(
    link: String,
    state: tauri::State<'_, Shared>,
) -> Result<download::Probed, String> {
    let link = download::tidy_link(&link);
    let (vendor, os_build) = {
        let app = state.app();
        let listed = app.port_at(&link);
        if listed.is_some() {
            return Ok(download::Probed::Git { link, listed });
        }
        (
            download::Vendor::from_word(app.gpu_vendor()),
            app.hardware().os_build,
        )
    };
    tauri::async_runtime::spawn_blocking(move || download::probe(&link, vendor, os_build, true))
        .await
        .map_err(|error| error.to_string())?
        .map_err(|error| i18n::localize(&error))
}

#[tauri::command]
async fn project_update_notes(
    repo: String,
    state: tauri::State<'_, Shared>,
) -> Result<update_notes::Notes, String> {
    let key = state.app().update_notes_key(&repo).ok_or("unavailable")?;
    tauri::async_runtime::spawn_blocking(move || update_notes::get(key))
        .await
        .map_err(|_| "unavailable".to_string())?
}

#[tauri::command]
async fn dvr_mod_releases(repos: Vec<String>) -> Result<Vec<dvr_mods::Release>, String> {
    tauri::async_runtime::spawn_blocking(move || dvr_mods::releases(&repos))
        .await
        .map_err(|_| "unavailable".to_string())
}

#[tauri::command]
async fn dvr_mods_catalog() -> Result<Vec<dvr_mods::CatalogMod>, String> {
    tauri::async_runtime::spawn_blocking(dvr_mods::catalog)
        .await
        .map_err(|_| "unavailable".to_string())
}

#[tauri::command]
async fn dvr_mod_details(
    source: String,
    owner: Option<String>,
    slug: Option<String>,
) -> Result<mod_details::Details, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let vm6 = owner.as_deref().zip(slug.as_deref());
        mod_details::details(&source, vm6)
    })
    .await
    .map_err(|_| "unavailable".to_string())
}

#[tauri::command]
async fn dvr_mod_images(repos: Vec<String>) -> Result<Vec<dvr_mods::PortImage>, String> {
    tauri::async_runtime::spawn_blocking(move || dvr_mods::mod_images(&repos))
        .await
        .map_err(|_| "unavailable".to_string())
}

#[tauri::command]
async fn dvr_port_images(repos: Vec<String>) -> Result<Vec<dvr_mods::PortImage>, String> {
    tauri::async_runtime::spawn_blocking(move || dvr_mods::port_images(&repos))
        .await
        .map_err(|_| "unavailable".to_string())
}

#[tauri::command]
async fn dvr_launcher_releases() -> Result<Vec<dvr_mods::LauncherRelease>, String> {
    tauri::async_runtime::spawn_blocking(dvr_mods::launcher_releases)
        .await
        .map_err(|_| "unavailable".to_string())?
}

#[tauri::command]
async fn build_activity_feed(id: String) -> Result<activity_api::Feed, String> {
    tauri::async_runtime::spawn_blocking(move || activity_api::feed(&id))
        .await
        .map_err(|_| "unavailable".to_string())?
        .map_err(|error| i18n::localize(&error))
}

#[tauri::command]
async fn project_versions(
    repo: String,
    state: tauri::State<'_, Shared>,
) -> Result<versions::Versions, String> {
    let (source, kept) = {
        let app = state.app();
        (
            app.versions_source(&repo).ok_or("unavailable")?,
            app.kept_versions(&repo),
        )
    };
    tauri::async_runtime::spawn_blocking(move || {
        versions::with_kept(versions::get(&source), &source, kept)
    })
    .await
    .map_err(|_| "unavailable".to_string())?
}

#[tauri::command]
async fn public_servers() -> Result<online::servers::List, String> {
    tauri::async_runtime::spawn_blocking(online::servers::list)
        .await
        .map_err(|_| "unavailable".to_string())
}

#[tauri::command]
async fn ingame_bar_info() -> Option<ingame_bar::Info> {
    ingame_bar::info()
}

#[tauri::command]
async fn start_hold_info() -> Option<start_hold::Info> {
    start_hold::info()
}

#[tauri::command]
async fn start_hold_do(
    what: String,
    rect: Option<[f64; 4]>,
    scale: Option<f64>,
) -> Result<(), String> {
    match (what.as_str(), rect) {
        ("skip", _) => start_hold::skip(),
        ("button", Some(rect)) => start_hold::button(rect, scale.unwrap_or(1.0)),
        _ => return Err(format!("unknown: {what}")),
    }
    Ok(())
}

#[tauri::command]
async fn ingame_bar_do(what: String, handle: tauri::AppHandle) -> Result<(), String> {
    match what.as_str() {
        "launcher" => {
            ingame_bar::show_launcher(&handle);
            Ok(())
        }
        "stop" => {
            ingame_bar::mark_stopping();
            off_window(handle, |state, handle| {
                act_now(Action::Stop, state, handle).map(|_| ())
            })
            .await
        }
        _ => Err(format!("unknown: {what}")),
    }
}

static SHOWN_ONCE: AtomicBool = AtomicBool::new(false);

fn wait_for_previous() {
    let Some(pid) = std::env::args().find_map(|a| {
        a.strip_prefix("--after=")
            .and_then(|p| p.parse::<u32>().ok())
    }) else {
        return;
    };
    let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while platform::process_alive(pid) && std::time::Instant::now() < until {
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
}

#[tauri::command]
fn tray_do(what: String, handle: tauri::AppHandle) -> Result<(), String> {
    tray::act(&handle, &what)
}

fn start_hidden() -> bool {
    std::env::args().any(|a| a == "--hidden")
}

#[tauri::command]
fn main_ready(handle: tauri::AppHandle) {
    if !SHOWN_ONCE.swap(true, Ordering::Relaxed) && !(start_hidden() && tray::available()) {
        tray::show_main(&handle);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if let Some(code) = nv_heap::run_if_asked(&args).or_else(|| nv_cache::run_if_asked(&args)) {
        std::process::exit(code);
    }
    platform::init_environment();
    proxy::apply(settings_store::load().proxy_url());
    cli::run_if_asked();
    wait_for_previous();
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            tray::show_main(app);
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(
            tauri_plugin_window_state::Builder::default()
                .with_state_flags(
                    tauri_plugin_window_state::StateFlags::all()
                        - tauri_plugin_window_state::StateFlags::VISIBLE,
                )
                .with_denylist(&[
                    splash::LABEL,
                    update_screen::LABEL,
                    ingame_bar::LABEL,
                    start_hold::LABEL,
                    tray::LABEL,
                ])
                .build(),
        )
        .plugin(tauri_plugin_opener::init())
        .register_uri_scheme_protocol(splash::SCHEME, |_, request| splash::serve(request))
        .setup(|tauri_app| {
            splash::init(tauri_app.handle().clone());
            ingame_bar::init(tauri_app.handle().clone());
            start_hold::init(tauri_app.handle().clone());
            #[cfg(target_os = "macos")]
            install_macos_menu(&tauri_app.handle().clone())?;
            let handle = tauri_app.handle().clone();
            let ctx = notify::Ctx::new(move || {
                let _ = handle.emit("launcher://changed", ());
            });
            let mut app = App::new(ctx, settings_store::load());
            app.recover_saves();
            app.copy_left_behind();
            launcher::recover_perf_tests(platform::programs_running_under);
            discord::configure(!app.saved.discord_presence_off, &app.saved.discord_show);
            online::session::init(app.ctx.clone());
            app.online_recover();
            app.arm_autoplay(launcher::plain_start(std::env::args()));
            tauri_app.manage(Shared {
                app: Mutex::new(app),
                written: Mutex::new(String::new()),
            });
            if let Some(window) = tauri_app.get_webview_window("main") {
                glass(&window);
                let handle = tauri_app.handle().clone();
                webview_guard::watch(
                    &window,
                    std::sync::Arc::new(move |line: String| {
                        eprintln!("{line}");
                        webview_guard::record(&line);
                        if let Some(shared) = handle.try_state::<Shared>() {
                            if let Ok(app) = shared.app.try_lock() {
                                app.note(line);
                            }
                        }
                    }),
                );
            }
            if let Err(error) = tray::init(tauri_app.handle()) {
                eprintln!("tray: {error}");
            }
            std::thread::spawn(crate::housekeeping::on_start);
            launcher::ahead::watch(tauri_app.handle().clone());
            let handle = tauri_app.handle().clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_secs(5));
                if let Some(main) = handle.get_webview_window("main") {
                    if !main.is_visible().unwrap_or(true)
                        && !SHOWN_ONCE.swap(true, Ordering::Relaxed)
                        && !(start_hidden() && tray::available())
                    {
                        tray::show_main(&handle);
                    }
                }
            });
            let handle = tauri_app.handle().clone();
            std::thread::spawn(move || loop {
                std::thread::sleep(std::time::Duration::from_secs(2));
                let state = handle.state::<Shared>();
                let mut app = state.app();
                app.advance_bulk();
                if app.settle_move() {
                    state.persist(&app);
                }
            });
            let handle = tauri_app.handle().clone();
            std::thread::spawn(move || {
                for _ in 0..150 {
                    std::thread::sleep(std::time::Duration::from_secs(2));
                    let state = handle.state::<Shared>();
                    if !state.app().has_projects() {
                        continue;
                    }
                    let scan = elsewhere::scan();
                    let kits = dvr_kits::adopt_from(&scan.kit_roots);
                    let places = {
                        let mut app = state.app();
                        if app.adopt_elsewhere(&scan, kits) {
                            state.persist(&app);
                            app.ctx.request_repaint();
                        }
                        app.story_places("")
                    };
                    launcher::keep_stories(places);
                    break;
                }
                let state = handle.state::<Shared>();
                let mut app = state.app();
                if app.tell_brought_over() {
                    state.persist(&app);
                    app.ctx.request_repaint();
                }
            });
            let handle = tauri_app.handle().clone();
            std::thread::spawn(move || loop {
                std::thread::sleep(std::time::Duration::from_secs(5 * 60));
                handle.state::<Shared>().app().quiet_refresh();
                let bench = launcher::workspace().join("bench");
                portwatch::refresh(bench.clone(), || {});
                let _ = bench::aggregate(&bench, || {});
            });
            let handle = tauri_app.handle().clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_secs(20));
                loop {
                    look_for_mod_updates(&handle.state::<Shared>());
                    std::thread::sleep(std::time::Duration::from_secs(5 * 60));
                }
            });
            let handle = tauri_app.handle().clone();
            std::thread::spawn(move || loop {
                std::thread::sleep(std::time::Duration::from_secs(60));
                let unseen = tray::available()
                    && handle
                        .get_webview_window("main")
                        .is_some_and(|w| !w.is_visible().unwrap_or(true));
                let restarted = {
                    let state = handle.state::<Shared>();
                    let mut app = state.app();
                    let ctx = app.ctx.clone();
                    app.auto_check(&ctx);
                    app.updater
                        .check_if_due(&ctx, std::time::Duration::from_secs(5 * 60));
                    app.update_quietly(&ctx, unseen)
                };
                if restarted {
                    update_screen::QUITTING.store(true, Ordering::Relaxed);
                    handle.exit(0);
                    return;
                }
            });
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() != "main" {
                return;
            }
            if let tauri::WindowEvent::Focused(true) = event {
                if let Some(main) = window.app_handle().get_webview_window("main") {
                    webview_guard::redraw_if_stale(&main);
                }
                if let Some(shared) = window.try_state::<Shared>() {
                    if let Ok(mut state) = shared.app.try_lock() {
                        if state.game_on() {
                            if let Some(main) = window.app_handle().get_webview_window("main") {
                                webview_guard::nudge(&main);
                            }
                        }
                        let ctx = state.ctx.clone();
                        state
                            .updater
                            .check_if_due(&ctx, std::time::Duration::from_secs(60));
                    }
                }
            }
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let quit = window
                    .try_state::<Shared>()
                    .and_then(|s| s.app.try_lock().ok().map(|a| a.saved.quit_on_close))
                    .unwrap_or(false);
                if !quit && tray::available() {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            snapshot,
            act,
            log,
            agent_events,
            project_update_notes,
            project_versions,
            public_servers,
            dvr_mod_releases,
            dvr_mods_catalog,
            dvr_launcher_releases,
            dvr_port_images,
            dvr_mod_images,
            dvr_mod_details,
            build_activity_feed,
            probe_link,
            window_look,
            ingame_bar_info,
            ingame_bar_do,
            start_hold_info,
            start_hold_do,
            tray_do,
            main_ready
        ])
        .build(tauri::generate_context!())
        .expect("DVR Launcher could not start")
        .run(|app, event| match event {
            tauri::RunEvent::Exit => {
                git_locks::stop_all();
                if let Some(shared) = app.try_state::<Shared>() {
                    for _ in 0..20 {
                        if let Ok(mut state) = shared.app.try_lock() {
                            state.install_update_on_exit();
                            break;
                        }
                        std::thread::sleep(std::time::Duration::from_millis(100));
                    }
                }
            }
            #[cfg(target_os = "macos")]
            tauri::RunEvent::Reopen { .. } => tray::show_main(app),
            _ => {
                let _ = app;
            }
        });
}

#[cfg(target_os = "macos")]
fn install_macos_menu(app: &tauri::AppHandle) -> tauri::Result<()> {
    use tauri::menu::{AboutMetadata, Menu, PredefinedMenuItem, Submenu};

    let name = brand::NAME;
    let app_menu = Submenu::with_items(
        app,
        name,
        true,
        &[
            &PredefinedMenuItem::about(
                app,
                Some(&format!("About {name}")),
                Some(AboutMetadata::default()),
            )?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::services(app, None)?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::hide(app, Some(&format!("Hide {name}")))?,
            &PredefinedMenuItem::hide_others(app, None)?,
            &PredefinedMenuItem::show_all(app, None)?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::quit(app, Some(&format!("Quit {name}")))?,
        ],
    )?;
    let edit = Submenu::with_items(
        app,
        "Edit",
        true,
        &[
            &PredefinedMenuItem::undo(app, None)?,
            &PredefinedMenuItem::redo(app, None)?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::cut(app, None)?,
            &PredefinedMenuItem::copy(app, None)?,
            &PredefinedMenuItem::paste(app, None)?,
            &PredefinedMenuItem::select_all(app, None)?,
        ],
    )?;
    let window = Submenu::with_items(
        app,
        "Window",
        true,
        &[
            &PredefinedMenuItem::minimize(app, None)?,
            &PredefinedMenuItem::maximize(app, Some("Zoom"))?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::close_window(app, None)?,
        ],
    )?;
    let menu = Menu::with_items(app, &[&app_menu, &edit, &window])?;
    app.set_menu(menu)?;
    Ok(())
}

fn glass(window: &tauri::WebviewWindow) {
    apply_glass(window, true, true, [12, 10, 18]);
}

#[tauri::command]
fn window_look(window: tauri::WebviewWindow, dark: bool, glass: bool, tint: [u8; 3]) {
    let _ = window.set_theme(Some(if dark {
        tauri::Theme::Dark
    } else {
        tauri::Theme::Light
    }));
    let target = window.clone();
    let _ = window.run_on_main_thread(move || apply_glass(&target, dark, glass, tint));
}

fn apply_glass(window: &tauri::WebviewWindow, dark: bool, glass: bool, tint: [u8; 3]) {
    #[cfg(windows)]
    {
        let _ = window_vibrancy::clear_mica(window);
        let _ = window_vibrancy::clear_acrylic(window);
        if glass && window_vibrancy::apply_mica(window, Some(dark)).is_err() {
            let _ = window_vibrancy::apply_acrylic(window, Some((tint[0], tint[1], tint[2], 200)));
        }
    }
    #[cfg(target_os = "macos")]
    {
        let _ = window_vibrancy::clear_vibrancy(window);
        if glass {
            let material = if dark {
                window_vibrancy::NSVisualEffectMaterial::HudWindow
            } else {
                window_vibrancy::NSVisualEffectMaterial::Sidebar
            };
            let _ = window_vibrancy::apply_vibrancy(window, material, None, Some(12.0));
        }
    }
    let _ = (window, dark, glass, tint);
}
