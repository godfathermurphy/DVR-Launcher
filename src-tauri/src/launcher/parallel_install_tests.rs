use super::*;
use std::{
    fs, thread,
    time::{SystemTime, UNIX_EPOCH},
};

const FIXTURE_ROOT: &str = "VILAUNCHER_TEST_PARALLEL_INSTALL_ROOT";
const TEST_NAME: &str =
    "launcher::parallel_install_tests::two_installs_and_an_update_build_one_at_a_time";

pub(super) fn in_own_process(variable: &str, test: &str) -> Option<PathBuf> {
    if let Some(root) = std::env::var_os(variable) {
        return Some(PathBuf::from(root));
    }
    let temp = std::env::temp_dir();
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = temp.join(format!("vilauncher-fixture-{}-{stamp}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let result = Command::new(std::env::current_exe().unwrap())
        .env(variable, &root)
        .env("LOCALAPPDATA", &root)
        .env("CARGO_NET_OFFLINE", "true")
        .env("GIT_ALLOW_PROTOCOL", "file")
        .args(["--exact", test, "--nocapture"])
        .output();
    assert_eq!(
        root.canonicalize().unwrap().parent(),
        Some(temp.canonicalize().unwrap().as_path())
    );
    fs::remove_dir_all(&root).unwrap();
    let output = result.unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success() && stdout.contains("1 passed"),
        "{stdout}\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    None
}

pub(super) fn test_install(ctx: &Ctx, project: &Project, root: &Path) {
    let job = Arc::new(Mutex::new(Job::default()));
    install(
        &job,
        ctx,
        project,
        false,
        &mut test_launch(root.join("no-game")),
    )
    .unwrap_or_else(|error| panic!("{error}\n{}", job.lock().unwrap().log.join("\n")));
}

#[test]
fn two_installs_and_an_update_build_one_at_a_time() {
    let Some(root) = in_own_process(FIXTURE_ROOT, TEST_NAME) else {
        return;
    };

    set_install_dir(root.join("workspace").to_str().unwrap());
    let ctx = Ctx::new(|| {});
    let mut builds = ProjectBuilds::default();
    let names = ["fixture_update", "fixture_install_a", "fixture_install_b"];
    let ready = root.join("ready");
    fs::create_dir(&ready).unwrap();
    let projects = names.map(|name| make_project(&root, name));

    let update = &projects[0];
    let first = builds.start(&update.repo, 1).unwrap();
    install(
        &first,
        &ctx,
        update,
        false,
        &mut test_launch(root.join("no-game")),
    )
    .unwrap_or_else(|error| panic!("{error}\n{}", first.lock().unwrap().log.join("\n")));
    first.lock().unwrap().running = false;
    let prior = repo_state(update).built.unwrap();
    assert!(installed_exe(&update.repo).is_file());
    let program = project_exe(update).unwrap();
    assert_eq!(program, installed_exe(&update.repo));
    assert_eq!(
        program.file_name().unwrap(),
        std::ffi::OsStr::new(&crate::platform::exe_name("fixture_update"))
    );
    assert!(!program.with_file_name("D3D12").exists());
    assert!(update.runs_standalone());
    renamed_victory_is_installed(&root, &ctx);

    for name in names {
        let source = root.join(name);
        fs::write(source.join("build.rs"), alone(&ready, name)).unwrap();
        git(&source, &["add", "build.rs"]);
        git(&source, &["commit", "-qm", "Refuse a concurrent build"]);
    }

    thread::scope(|scope| {
        let mut workers = Vec::new();
        for (index, project) in projects.iter().enumerate() {
            let job = builds.start(&project.repo, index as u64 + 2).unwrap();
            let ctx = ctx.clone();
            let game_dir = root.join("no-game");
            workers.push(scope.spawn(move || {
                install(&job, &ctx, project, index == 0, &mut test_launch(game_dir))
                    .unwrap_or_else(|error| {
                        panic!("{error}\n{}", job.lock().unwrap().log.join("\n"))
                    });
                job.lock().unwrap().running = false;
            }));
        }
        for worker in workers {
            worker.join().unwrap();
        }
    });

    for project in &projects {
        let state = repo_state(project);
        assert!(state.installed);
        assert_eq!(state.built, state.remote);
        assert!(installed_exe(&project.repo).is_file());
        let log = builds
            .get(&project.repo)
            .unwrap()
            .lock()
            .unwrap()
            .log
            .join("\n");
        assert!(
            log.contains(&format!("built alone: {}", project.name)),
            "{log}"
        );
        for other in projects.iter().filter(|other| other.repo != project.repo) {
            assert!(
                !log.contains(&format!("built alone: {}", other.name)),
                "{log}"
            );
        }
    }
    assert_eq!(
        previous::previous_commit(&previous_dir(&update.repo)).as_deref(),
        Some(prior.as_str())
    );
}

fn renamed_victory_is_installed(root: &Path, ctx: &Ctx) {
    let dir = root.join("renamed_victory");
    let write = |path: &str, text: &str| {
        let path = dir.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    };
    let package =
        |name: &str| format!("[package]\nname = '{name}'\nversion = '0.1.0'\nedition = '2021'\n");
    write(
        "Cargo.toml",
        "[workspace]\nresolver = '2'\nmembers = ['apps/victory', 'victory-hle', 'xtask']\n",
    );
    write(
        "apps/victory/Cargo.toml",
        &format!(
            "{}[[bin]]\nname = 'valhalla'\npath = 'src/main.rs'\n",
            package("victory")
        ),
    );
    write("apps/victory/src/main.rs", "fn main() {}\n");
    write("victory-hle/Cargo.toml", &package("victory-hle"));
    write("victory-hle/src/lib.rs", "");
    write("xtask/Cargo.toml", &package("xtask"));
    write("xtask/src/main.rs", "fn main() {}\n");
    git(&dir, &["init", "-q"]);
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-qm", "Initial fixture"]);
    for custom in [true, false] {
        let project = Project {
            name: "renamed".into(),
            custom,
            repo: url::Url::from_directory_path(&dir).unwrap().to_string(),
            ..test_project()
        };
        let job = Arc::new(Mutex::new(Job::default()));
        let target = target_dir(&project.repo);
        build_project(&job, ctx, &project, &dir, &target, false, false)
            .unwrap_or_else(|error| panic!("{error}\n{}", job.lock().unwrap().log.join("\n")));
        assert_eq!(
            project_exe(&project).unwrap(),
            target
                .join("release")
                .join(crate::platform::exe_name("valhalla"))
        );
        assert!(!project.runs_standalone());
        assert!(project_installed(&project.repo));
    }
}

pub(super) fn make_project(root: &Path, name: &str) -> Project {
    let dir = root.join(name);
    fs::create_dir_all(dir.join("src")).unwrap();
    fs::write(
        dir.join("Cargo.toml"),
        format!("[package]\nname = '{name}'\nversion = '0.1.0'\nedition = '2021'\n"),
    )
    .unwrap();
    fs::write(dir.join("src/main.rs"), "fn main() {}\n").unwrap();
    git(&dir, &["init", "-q"]);
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-qm", "Initial fixture"]);
    Project {
        name: name.into(),
        repo: url::Url::from_directory_path(dir).unwrap().to_string(),
        ..test_project()
    }
}

pub(super) fn git(dir: &Path, args: &[&str]) {
    let output = tools::git()
        .current_dir(dir)
        .args([
            "-c",
            "user.name=Fixture",
            "-c",
            "user.email=fixture@example.invalid",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "core.hooksPath=.git/no-hooks",
        ])
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn alone(ready: &Path, name: &str) -> String {
    format!(
        r#"
fn main() {{
    let mark = std::path::Path::new({path:?}).join("building");
    let name = {name:?};
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&mark)
        .expect("another build is compiling at the same time");
    std::thread::sleep(std::time::Duration::from_millis(1500));
    std::fs::remove_file(&mark).unwrap();
    println!("cargo:warning=built alone: {{name}}");
}}
"#,
        path = ready.to_str().unwrap(),
    )
}

#[cfg(windows)]
fn port_zip(path: &Path, files: &[(&str, &str)]) {
    use std::io::Write;
    let mut writer = zip::ZipWriter::new(fs::File::create(path).unwrap());
    for (name, text) in files {
        writer
            .start_file(*name, zip::write::SimpleFileOptions::default())
            .unwrap();
        writer.write_all(text.as_bytes()).unwrap();
    }
    writer.finish().unwrap();
}

#[cfg(windows)]
#[test]
fn a_port_updates_over_itself_and_a_wrong_download_leaves_it_whole() {
    let Some(root) = in_own_process(
        "DVR_TEST_PORT_UPDATE_ROOT",
        "launcher::parallel_install_tests::a_port_updates_over_itself_and_a_wrong_download_leaves_it_whole",
    ) else {
        return;
    };
    set_install_dir(root.join("workspace").to_str().unwrap());
    let p = Project {
        name: "vodka".into(),
        repo: "skuza-oss/vodka".into(),
        ..test_project()
    };
    let job = Arc::new(Mutex::new(Job::default()));
    let ctx = crate::notify::Ctx::new(|| {});
    let zip = root.join("download.zip");
    let install = |asset: &str, tag: &str| {
        install_file(
            &job,
            &ctx,
            &p,
            true,
            &zip,
            (asset, "https://github.com/skuza-oss/vodka/releases"),
            release::Kind::Zip,
            tag,
            None,
        )
    };
    let app = target_dir(&p.repo).join(release::FOLDER).join("app");
    fs::create_dir_all(target_dir(&p.repo).join(release::FOLDER)).unwrap();
    let read = |name: &str| fs::read_to_string(app.join(name)).unwrap();

    port_zip(
        &zip,
        &[
            ("vodka.exe", "MZ one"),
            ("vodka-launcher.exe", "MZ"),
            ("shader-replace/a.dxil", "one"),
        ],
    );
    assert_eq!(install("vodka-win64.zip", "v0.8.1"), Ok(true));
    fs::create_dir_all(app.join("mods")).unwrap();
    fs::write(app.join("mods/ViceHook.dll"), "mod").unwrap();
    fs::write(app.join("settings.ini"), "mine").unwrap();

    port_zip(
        &zip,
        &[
            ("vodka.exe", "MZ two"),
            ("vodka-launcher.exe", "MZ"),
            ("shader-replace/a.dxil", "two"),
            ("shader-replace/b.dxil", "two"),
        ],
    );
    assert_eq!(install("vodka-win64.zip", "v0.9.0-rc.4"), Ok(true));
    assert_eq!(read("vodka.exe"), "MZ two");
    assert_eq!(read("shader-replace/a.dxil"), "two");
    assert_eq!(read("mods/ViceHook.dll"), "mod");
    assert_eq!(read("settings.ini"), "mine");
    assert_eq!(installed_version(&p.repo).as_deref(), Some("v0.9.0-rc.4"));
    assert!(crate::ready_update::missing_files(&app).is_empty());
    fs::remove_file(app.join("mods/ViceHook.dll")).unwrap();
    assert!(
        crate::ready_update::missing_files(&app).is_empty(),
        "a mod the player removes is not one of the port's files"
    );

    port_zip(&zip, &[("virage.exe", "MZ other")]);
    let refused = install("virage-0.9.0-rc.4-win64.zip", "v0.9.0-rc.4").unwrap_err();
    assert!(refused.contains("virage.exe"), "{refused}");
    assert_eq!(read("vodka.exe"), "MZ two");
    assert!(!app.join("virage.exe").exists());
    assert_eq!(read("settings.ini"), "mine");

    fs::remove_file(app.join("vodka.exe")).unwrap();
    assert_eq!(
        crate::ready_update::missing_files(&app),
        ["vodka.exe".to_owned()]
    );
    assert!(runnable(app.join("vodka.exe"))
        .unwrap_err()
        .starts_with(FILES_GONE));
}
