use super::*;

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Folder {
        let dir = std::env::temp_dir().join(format!("dvr-ahead-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Folder(dir)
    }

    fn put(&self, name: &str, bytes: usize) -> PathBuf {
        let path = self.0.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, vec![7u8; bytes]).unwrap();
        path
    }

    fn aged(&self, name: &str, bytes: usize, minutes: u64) -> PathBuf {
        let path = self.put(name, bytes);
        let at = SystemTime::now() - Duration::from_secs(minutes * 60);
        std::fs::File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(at)
            .unwrap();
        path
    }

    fn port(&self) -> Port {
        Port {
            program: self.0.join("app").join("dvr-no-such-port.exe"),
            cache: self.0.clone(),
            replaced: vec![self.0.join("dvr-shader-replace")],
        }
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn paths(items: &[Item]) -> Vec<PathBuf> {
    items.iter().map(|item| item.path.clone()).collect()
}

fn early(folder: &Folder, lines: usize) -> PathBuf {
    let list = folder.0.join("pipelines/early-pipelines.txt");
    std::fs::create_dir_all(list.parent().unwrap()).unwrap();
    std::fs::write(&list, "1c669359b3e3eb99178cced0fd7d4ce5\n".repeat(lines)).unwrap();
    list
}

#[test]
fn a_port_that_makes_what_it_draws_first_gets_those_files_read() {
    let folder = Folder::new("early");
    folder.aged("pipelines/blobs-old/1c/x.pso", 900, 900);
    std::thread::sleep(Duration::from_millis(30));
    let list = early(&folder, 2);
    let second = folder.aged("pipelines/blobs-new/1e/second.pso", 900, 40);
    let first = folder.aged("pipelines/blobs-new/ff/first.pso", 900, 50);
    folder.aged("pipelines/blobs-new/00/later.pso", 900, 5);
    let shader = folder.put("dvr-shader-replace/heap/6318.dxil", 300);
    let book = folder.put("pipelines/known-pipelines.bin", 5000);
    folder.put("pipelines/first-start.lock", 0);
    folder.put("pipelines/warm-children.log", 4000);
    folder.put("shaders/translator-1/aa/shader", 900);
    let items = plan(&folder.port(), GIB, false, &Stop::default());
    assert_eq!(paths(&items), [shader, list, book, first, second]);
}

#[test]
fn a_port_that_reads_them_all_gets_the_newest_files_first() {
    let folder = Folder::new("newest");
    std::fs::create_dir_all(folder.0.join("pipelines")).unwrap();
    let list = folder.0.join("pipelines/drawn-pipelines.txt");
    std::fs::write(&list, "1c669359b3e3eb99178cced0fd7d4ce5\n").unwrap();
    let old = folder.aged("shaders/aa/old", 800, 90);
    let new = folder.aged("shaders/ab/new", 800, 10);
    let blob = folder.aged("pipelines/blobs/1c/other-name", 800, 40);
    let all = plan(&folder.port(), GIB, false, &Stop::default());
    assert_eq!(paths(&all), [list.clone(), new.clone(), blob, old]);
    let less = plan(&folder.port(), 900, false, &Stop::default());
    assert_eq!(paths(&less), [list.clone(), new], "no more than the room");
    let slow = plan(&folder.port(), GIB, true, &Stop::default());
    assert_eq!(
        paths(&slow),
        [list],
        "a hard disk reads no thousands of files"
    );
}

#[test]
fn every_file_is_read_and_a_stop_ends_it() {
    let folder = Folder::new("read");
    let list = std::fs::metadata(early(&folder, 2)).unwrap().len();
    folder.put("pipelines/blobs-new/1c/a.pso", 900);
    folder.put("pipelines/blobs-new/1e/b.pso", 900);
    let port = folder.port();
    let done = open(port.clone(), &Stop::default()).read(Pace::Play, &|| true);
    assert_eq!((done.driver, done.files), (0, 3));
    assert_eq!(done.bytes, 1800 + list);
    assert!(!done.stopped && !done.there);
    let stop = Stop::default();
    stop.set();
    let done = open(port, &stop).read(Pace::Play, &|| true);
    assert_eq!((done.files, done.stopped), (0, true));
}

#[test]
fn files_already_in_memory_are_not_read_again() {
    let folder = Folder::new("there");
    let items: Vec<Item> = (0..200)
        .map(|n| Item {
            path: folder.put(&format!("{n}"), 2000),
            bytes: 2000,
        })
        .collect();
    let mut buffer = vec![0u8; BUFFER];
    for item in &items {
        read_whole(&item.path, &mut buffer).unwrap();
    }
    assert!((0..5).any(|_| in_memory(&items, &Stop::default())));
    assert!(
        !in_memory(&items[..10], &Stop::default()),
        "too few to tell"
    );
    let gone: Vec<Item> = items
        .iter()
        .map(|item| Item {
            path: item.path.with_extension("gone"),
            bytes: 1,
        })
        .collect();
    assert!(!in_memory(&gone, &Stop::default()));
}

#[test]
fn the_driver_files_never_take_all_the_room() {
    assert_eq!(shares(10 * GIB, 2 * GIB, false), (2 * GIB, 8 * GIB));
    assert_eq!(shares(10 * GIB, 9 * GIB, false), (5 * GIB, 5 * GIB));
    assert_eq!(shares(10 * GIB, 9 * GIB, true), (9 * GIB, GIB));
    assert_eq!(Pace::Play.room(GIB), 0);
    assert_eq!(Pace::Play.room(8 * GIB), 6 * GIB + GIB / 2);
    assert_eq!(Pace::Quiet.room(8 * GIB), 6 * GIB);
    assert_eq!(Pace::Play.readers(20, false), 10);
    assert_eq!(Pace::Quiet.readers(20, false), 4);
    assert_eq!(Pace::Play.readers(20, true), 1);
}

#[test]
fn the_memory_asked_for_follows_the_ports_own_rule() {
    let gb = |total: u64, logical: usize| room_for_workers(total * GIB, logical) * 2 / GIB;
    assert_eq!(gb(32, 20), 36, "12 at once, 1.5 GB each");
    assert_eq!(gb(16, 20), 12);
    assert_eq!(gb(64, 20), 45, "three quarters of 20 processors");
    assert_eq!(gb(16, 2), 6);
    assert_eq!(room_for_workers(32 * GIB - 100 * MIB, 20) * 2 / GIB, 36);
}

#[test]
fn the_line_in_the_log_says_what_was_read() {
    let done = Done {
        driver: 5287 * MIB,
        driver_secs: 2.41,
        files: 7059,
        bytes: 231 * MIB,
        secs: 5.2,
        ..Done::default()
    };
    assert_eq!(
        said(&done, "vodka.exe").unwrap(),
        "Read ahead into the PC's memory, so the port waits less for the drive and for Windows' check of each file: 5287 MB of NVIDIA's shader cache for vodka.exe in 2.4 s; 7059 of its shader files (231 MB) in 5.2 s."
    );
    assert_eq!(said(&Done::default(), "vodka.exe"), None);
}

#[cfg(windows)]
#[test]
fn a_view_leaves_the_file_free_for_the_driver() {
    use std::os::windows::fs::OpenOptionsExt;
    let folder = Folder::new("view");
    let path = folder.put("5d8aa918e0df0272.nvph", 3 << 20);
    let alone = || {
        std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .share_mode(0)
            .open(&path)
    };
    let handle = std::fs::File::open(&path).unwrap();
    assert!(alone().is_err(), "an open handle would be in the way");
    drop(handle);
    let view = sys::View::of(&path, 2 << 20).unwrap();
    assert_eq!(view.len, 2 << 20);
    view.bring(0, view.len);
    let file = alone().unwrap();
    file.set_len(6 << 20).unwrap();
    drop(file);
    drop(view);
    assert!(sys::View::of(&folder.put("empty", 0), 9).is_none());
}

#[test]
fn nothing_opens_once_a_program_starts() {
    let gate = Gate::new();
    let opens = |stop: &Stop| !gate.through(stop, || vec![1]).is_empty();
    let quiet = gate.quiet_turn();
    assert!(opens(&quiet));
    let play = gate.play_turn();
    assert!(!opens(&quiet), "Play ends the quiet reading");
    assert!(opens(&play));
    gate.shut();
    assert!(!opens(&play));
    let quiet = gate.quiet_turn();
    let again = gate.quiet_turn();
    assert!(!opens(&quiet) && opens(&again));
    gate.stop_quiet();
    assert!(!opens(&again));
}

#[test]
fn a_program_waits_for_the_file_being_opened() {
    let gate = Gate::new();
    let opened = AtomicBool::new(false);
    std::thread::scope(|scope| {
        let (inside, look) = std::sync::mpsc::channel();
        let (gate, opened) = (&gate, &opened);
        scope.spawn(move || {
            gate.through(&Stop::default(), || {
                inside.send(()).unwrap();
                std::thread::sleep(Duration::from_millis(150));
                opened.store(true, Relaxed);
                vec![1]
            })
        });
        look.recv().unwrap();
        gate.shut();
        assert!(opened.load(Relaxed));
    });
}

#[cfg(windows)]
#[test]
#[ignore = "reads a real port's cache: DVR_AHEAD_PROGRAM, DVR_AHEAD_CACHE, DVR_AHEAD_FILES"]
fn a_ports_files_with_and_without_the_reading_ahead() {
    use std::os::windows::fs::OpenOptionsExt;
    const NO_BUFFERING: u32 = 0x2000_0000;
    let var = |name: &str| std::env::var(name).unwrap_or_default();
    let cache = PathBuf::from(var("DVR_AHEAD_CACHE"));
    let port = Port {
        program: PathBuf::from(var("DVR_AHEAD_PROGRAM")),
        replaced: vec![cache.join("dvr-shader-replace")],
        cache,
    };
    let stop = Stop::default();
    let mut items = plan(&port, 64 * GIB, false, &stop);
    items.truncate(var("DVR_AHEAD_FILES").parse().unwrap_or(8000));
    let forget = |path: &Path| {
        let _ = std::fs::OpenOptions::new()
            .read(true)
            .custom_flags(NO_BUFFERING)
            .open(path);
    };
    let read_by = |threads: usize| {
        let began = Instant::now();
        let (next, files, bytes) = (AtomicUsize::new(0), AtomicUsize::new(0), AtomicU64::new(0));
        std::thread::scope(|scope| {
            for _ in 0..threads {
                scope.spawn(|| read_items(&items, &next, u64::MAX, &stop, &files, &bytes));
            }
        });
        let read = bytes.into_inner() / MIB;
        format!(
            "{} files, {read} MB, by {threads} threads in {:.2} s",
            files.into_inner(),
            began.elapsed().as_secs_f64()
        )
    };
    let free = || crate::platform::physical_memory().map_or(0, |(_, free)| free / MIB);
    println!("{} MB free", free());
    println!("the port, as it was: {}", read_by(12));
    for _ in 0..2 {
        items.iter().for_each(|item| forget(&item.path));
        println!("reading ahead: {}", read_by(Pace::Play.readers(20, false)));
        println!("the port after it: {}", read_by(12));
    }
    for (path, used) in driver_files(&port) {
        let whole = |name: &str| {
            let view = sys::View::of(&path, used).unwrap();
            let began = Instant::now();
            view.touch();
            let secs = began.elapsed().as_secs_f64();
            println!("{name}: {} MB through a view in {secs:.2} s", used / MIB);
        };
        for _ in 0..2 {
            println!("{} MB free", free());
            forget(&path);
            whole("the driver, cold");
            forget(&path);
            let began = Instant::now();
            let views = [sys::View::of(&path, used).unwrap()];
            bring(&views, u64::MAX, &stop, &AtomicU64::new(0));
            let secs = began.elapsed().as_secs_f64();
            println!("reading ahead: {} MB in {secs:.2} s", used / MIB);
            whole("the driver after it");
        }
    }
}
