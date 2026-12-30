use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime};

const MIB: u64 = 1 << 20;
const GIB: u64 = 1 << 30;
const PIECE: u64 = 64 * MIB;
const DRIVER_FILE: u64 = 64 * MIB;
const LARGEST: u64 = 512 * MIB;
const BUFFER: usize = 256 << 10;
const LOOK: Duration = Duration::from_millis(100);
const SAMPLE: usize = 48;
const IN_MEMORY: Duration = Duration::from_millis(1);
const STARVED: u64 = GIB;

static GATE: Gate = Gate::new();

fn held<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(PoisonError::into_inner)
}

#[derive(Clone, Default)]
pub(crate) struct Stop(Arc<AtomicBool>);

impl Stop {
    fn set(&self) {
        self.0.store(true, Relaxed);
    }

    fn is_set(&self) -> bool {
        self.0.load(Relaxed)
    }
}

struct Gate {
    shut: Mutex<bool>,
    quiet: Mutex<Option<Stop>>,
}

impl Gate {
    const fn new() -> Gate {
        Gate {
            shut: Mutex::new(false),
            quiet: Mutex::new(None),
        }
    }

    fn quiet_turn(&self) -> Stop {
        let stop = Stop::default();
        if let Some(before) = held(&self.quiet).replace(stop.clone()) {
            before.set();
        }
        *held(&self.shut) = false;
        stop
    }

    fn play_turn(&self) -> Stop {
        self.stop_quiet();
        *held(&self.shut) = false;
        Stop::default()
    }

    fn stop_quiet(&self) {
        if let Some(quiet) = held(&self.quiet).take() {
            quiet.set();
        }
    }

    fn shut(&self) {
        *held(&self.shut) = true;
    }

    fn through<T>(&self, stop: &Stop, open: impl FnOnce() -> Vec<T>) -> Vec<T> {
        let shut = held(&self.shut);
        if *shut || stop.is_set() {
            Vec::new()
        } else {
            open()
        }
    }
}

pub(crate) fn quiet_turn() -> Stop {
    GATE.quiet_turn()
}

pub(crate) fn play_turn() -> Stop {
    GATE.play_turn()
}

pub(crate) fn stop_quiet() {
    GATE.stop_quiet();
}

pub(crate) fn shut() {
    GATE.shut();
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Port {
    pub program: PathBuf,
    pub cache: PathBuf,
    pub replaced: Vec<PathBuf>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Pace {
    Quiet,
    Play,
}

impl Pace {
    fn readers(self, logical: usize, hdd: bool) -> usize {
        match (self, hdd) {
            (_, true) => 1,
            (Pace::Quiet, _) => (logical / 5).clamp(2, 4),
            (Pace::Play, _) => (logical / 2).clamp(3, 12),
        }
    }

    fn room(self, free: u64) -> u64 {
        match self {
            Pace::Quiet => free / 4 * 3,
            Pace::Play => free.saturating_sub(GIB + GIB / 2),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Item {
    path: PathBuf,
    bytes: u64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Done {
    pub driver: u64,
    pub driver_secs: f64,
    pub files: usize,
    pub bytes: u64,
    pub secs: f64,
    pub there: bool,
    pub stopped: bool,
}

pub(crate) struct Ahead {
    port: Port,
    stop: Stop,
    driver: Vec<sys::View>,
}

pub(crate) fn open(port: Port, stop: &Stop) -> Ahead {
    let driver = GATE.through(stop, || {
        driver_files(&port)
            .iter()
            .filter_map(|(path, used)| sys::View::of(path, *used))
            .collect()
    });
    Ahead {
        port,
        stop: stop.clone(),
        driver,
    }
}

fn driver_files(port: &Port) -> Vec<(PathBuf, u64)> {
    let program = port.program.file_name().and_then(|name| name.to_str());
    crate::nv_cache::folder()
        .zip(program)
        .map(|(folder, program)| crate::nv_cache::main_files(&folder, program, DRIVER_FILE))
        .unwrap_or_default()
}

impl Ahead {
    pub(crate) fn read(self, pace: Pace, on: &dyn Fn() -> bool) -> Done {
        let Ahead { port, stop, driver } = self;
        let began = Instant::now();
        let free = || crate::platform::physical_memory().map(|(_, free)| free);
        let Some(room) = free().map(|free| pace.room(free)) else {
            return Done::default();
        };
        let logical = std::thread::available_parallelism().map_or(4, |n| n.get());
        let hdd = crate::platform::on_hdd(&port.cache);
        let readers = pace.readers(logical, hdd);
        let all: u64 = driver.iter().map(|view| view.len).sum();
        let (driver_bytes, driver_micros) = (AtomicU64::new(0), AtomicU64::new(0));
        let (files, bytes) = (AtomicUsize::new(0), AtomicU64::new(0));
        let there = AtomicBool::new(false);
        let (driver_room, file_room) = shares(room, all, hdd);
        std::thread::scope(|scope| {
            let bringing = scope.spawn(|| {
                sys::ease_thread(pace);
                bring(&driver, driver_room, &stop, &driver_bytes);
                driver_micros.store(began.elapsed().as_micros() as u64, Relaxed);
                drop(driver);
            });
            let reading = scope.spawn(|| {
                sys::ease_thread(pace);
                let items = plan(&port, file_room, hdd, &stop);
                if in_memory(&items, &stop) {
                    there.store(true, Relaxed);
                } else {
                    let next = AtomicUsize::new(0);
                    std::thread::scope(|readers_scope| {
                        for _ in 0..readers {
                            readers_scope.spawn(|| {
                                sys::ease_thread(pace);
                                read_items(&items, &next, file_room, &stop, &files, &bytes);
                            });
                        }
                    });
                }
            });
            while !(bringing.is_finished() && reading.is_finished()) {
                if !on() || free().is_some_and(|free| free < STARVED) {
                    stop.set();
                }
                std::thread::sleep(LOOK);
            }
        });
        Done {
            driver: driver_bytes.into_inner(),
            driver_secs: driver_micros.into_inner() as f64 / 1e6,
            files: files.into_inner(),
            bytes: bytes.into_inner(),
            secs: began.elapsed().as_secs_f64(),
            there: there.into_inner(),
            stopped: stop.is_set(),
        }
    }
}

fn shares(room: u64, driver: u64, hdd: bool) -> (u64, u64) {
    let driver = if hdd {
        driver.min(room)
    } else {
        driver.min(room / 2)
    };
    (driver, room - driver)
}

fn bring(views: &[sys::View], room: u64, stop: &Stop, brought: &AtomicU64) {
    let mut left = room;
    for view in views {
        let mut at = 0;
        while at < view.len && left > 0 && !stop.is_set() {
            let len = PIECE.min(view.len - at).min(left);
            view.bring(at, len);
            brought.fetch_add(len, Relaxed);
            at += len;
            left -= len;
        }
    }
}

fn read_items(
    items: &[Item],
    next: &AtomicUsize,
    room: u64,
    stop: &Stop,
    files: &AtomicUsize,
    bytes: &AtomicU64,
) {
    let mut buffer = vec![0u8; BUFFER];
    while !stop.is_set() && bytes.load(Relaxed) < room {
        let Some(item) = items.get(next.fetch_add(1, Relaxed)) else {
            return;
        };
        if let Some(read) = read_whole(&item.path, &mut buffer) {
            files.fetch_add(1, Relaxed);
            bytes.fetch_add(read, Relaxed);
        }
    }
}

fn read_whole(path: &Path, buffer: &mut [u8]) -> Option<u64> {
    let mut file = std::fs::File::open(path).ok()?;
    let mut read = 0;
    loop {
        match file.read(buffer).ok()? {
            0 => return Some(read),
            n => read += n as u64,
        }
    }
}

fn in_memory(items: &[Item], stop: &Stop) -> bool {
    if items.len() < SAMPLE {
        return false;
    }
    let mut buffer = vec![0u8; BUFFER];
    let quick = items
        .iter()
        .step_by(items.len() / SAMPLE)
        .take(SAMPLE)
        .filter(|item| {
            let began = Instant::now();
            !stop.is_set()
                && read_whole(&item.path, &mut buffer).is_some()
                && began.elapsed() < IN_MEMORY
        })
        .count();
    quick * 10 >= SAMPLE * 9
}

fn plan(port: &Port, room: u64, hdd: bool, stop: &Stop) -> Vec<Item> {
    let pipelines = port.cache.join("pipelines");
    let blobs = newest_blobs(&pipelines);
    let mut items: Vec<Item> = port
        .replaced
        .iter()
        .flat_map(|folder| files_under(folder, 2, stop))
        .map(|(item, _)| item)
        .collect();
    items.extend(lists(&pipelines));
    if !hdd {
        items.extend(shaders(port, &pipelines, blobs.as_deref(), stop));
    }
    let mut left = room;
    items.retain(|item| {
        let fits = item.bytes <= left && item.bytes <= LARGEST;
        if fits {
            left -= item.bytes;
        }
        fits
    });
    items
}

fn lists(pipelines: &Path) -> Vec<Item> {
    let mut found: Vec<Item> = files_under(pipelines, 0, &Stop::default())
        .into_iter()
        .map(|(item, _)| item)
        .filter(|item| {
            item.bytes > 0
                && item
                    .path
                    .extension()
                    .is_some_and(|kind| kind == "bin" || kind == "txt")
        })
        .collect();
    found.sort_by_key(|item| item.bytes);
    found
}

fn newest_blobs(pipelines: &Path) -> Option<PathBuf> {
    let written = |entry: &std::fs::DirEntry| entry.metadata().and_then(|meta| meta.modified());
    folders_in(pipelines)
        .into_iter()
        .filter(|entry| entry.file_name().to_string_lossy().starts_with("blobs"))
        .max_by_key(|entry| {
            folders_in(&entry.path())
                .iter()
                .chain([entry])
                .filter_map(|entry| written(entry).ok())
                .max()
        })
        .map(|entry| entry.path())
}

fn folders_in(folder: &Path) -> Vec<std::fs::DirEntry> {
    std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .collect()
}

fn shaders(port: &Port, pipelines: &Path, blobs: Option<&Path>, stop: &Stop) -> Vec<Item> {
    let mut found = blobs
        .map(|blobs| files_under(blobs, 1, stop))
        .unwrap_or_default();
    let drawn = std::fs::read_to_string(pipelines.join("early-pipelines.txt"))
        .map_or(0, |list| list.lines().count());
    if drawn > 0 {
        found.sort_by_key(|(_, at)| *at);
        found.truncate(drawn);
    } else {
        found.extend(files_under(&port.cache.join("shaders"), 2, stop));
        found.sort_by_key(|(_, at)| std::cmp::Reverse(*at));
    }
    found.into_iter().map(|(item, _)| item).collect()
}

fn files_under(folder: &Path, deeper: u8, stop: &Stop) -> Vec<(Item, Option<SystemTime>)> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        if stop.is_set() {
            return found;
        }
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() && deeper > 0 {
            found.extend(files_under(&entry.path(), deeper - 1, stop));
        } else if kind.is_file() {
            if let Ok(meta) = entry.metadata() {
                let item = Item {
                    path: entry.path(),
                    bytes: meta.len(),
                };
                found.push((item, meta.modified().ok()));
            }
        }
    }
    found
}

pub(crate) fn said(done: &Done, program: &str) -> Option<String> {
    let mut parts = Vec::new();
    if done.driver > 0 {
        parts.push(format!(
            "{} MB of NVIDIA's shader cache for {program} in {:.1} s",
            done.driver / MIB,
            done.driver_secs
        ));
    }
    if done.there {
        parts.push("its shader files were still in memory".to_owned());
    } else if done.files > 0 {
        parts.push(format!(
            "{} of its shader files ({} MB) in {:.1} s",
            done.files,
            done.bytes / MIB,
            done.secs
        ));
    }
    (!parts.is_empty()).then(|| {
        format!(
            "Read ahead into the PC's memory, so the port waits less for the drive and for Windows' check of each file: {}{}.",
            parts.join("; "),
            if done.stopped {
                "; stopped before the end"
            } else {
                ""
            }
        )
    })
}

pub(crate) fn room_for_workers(total: u64, logical: usize) -> u64 {
    let by_memory = match total.div_ceil(GIB) {
        0..=16 => 4,
        17..=24 => 6,
        25..=32 => 12,
        33..=64 => 16,
        _ => 24,
    };
    let workers = (logical * 3 / 4).clamp(2, 24).min(by_memory);
    workers as u64 * (GIB + GIB / 2)
}

#[cfg(windows)]
mod sys {
    use super::Pace;
    use std::os::windows::io::AsRawHandle;
    use std::path::Path;
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::System::Memory::{
        CreateFileMappingW, MapViewOfFile, PrefetchVirtualMemory, UnmapViewOfFile, FILE_MAP_READ,
        MEMORY_MAPPED_VIEW_ADDRESS, PAGE_READONLY, WIN32_MEMORY_RANGE_ENTRY,
    };
    use windows_sys::Win32::System::Threading::{
        GetCurrentProcess, GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_LOWEST,
    };

    const IO_PRIORITY: i32 = 22;
    const LOW: u32 = 1;

    #[link(name = "ntdll")]
    extern "system" {
        fn NtSetInformationThread(
            thread: HANDLE,
            what: i32,
            value: *const core::ffi::c_void,
            len: u32,
        ) -> i32;
    }

    pub(super) struct View {
        at: usize,
        pub(super) len: u64,
    }

    impl View {
        pub(super) fn of(path: &Path, len: u64) -> Option<View> {
            let file = std::fs::File::open(path).ok()?;
            let len = len.min(file.metadata().ok()?.len());
            let size = usize::try_from(len).ok().filter(|size| *size > 0)?;
            unsafe {
                let section = CreateFileMappingW(
                    file.as_raw_handle(),
                    std::ptr::null(),
                    PAGE_READONLY,
                    0,
                    0,
                    std::ptr::null(),
                );
                if section.is_null() {
                    return None;
                }
                let view = MapViewOfFile(section, FILE_MAP_READ, 0, 0, size);
                CloseHandle(section);
                (!view.Value.is_null()).then_some(View {
                    at: view.Value as usize,
                    len,
                })
            }
        }

        pub(super) fn bring(&self, from: u64, len: u64) {
            let range = WIN32_MEMORY_RANGE_ENTRY {
                VirtualAddress: (self.at + from as usize) as *mut core::ffi::c_void,
                NumberOfBytes: len.min(self.len - from) as usize,
            };
            unsafe { PrefetchVirtualMemory(GetCurrentProcess(), 1, &range, 0) };
        }

        #[cfg(test)]
        pub(super) fn touch(&self) {
            for at in (0..self.len as usize).step_by(4096) {
                unsafe { std::ptr::read_volatile((self.at + at) as *const u8) };
            }
        }
    }

    impl Drop for View {
        fn drop(&mut self) {
            unsafe {
                UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS {
                    Value: self.at as *mut core::ffi::c_void,
                })
            };
        }
    }

    pub(super) fn ease_thread(pace: Pace) {
        if pace == Pace::Play {
            return;
        }
        unsafe {
            SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_LOWEST);
            NtSetInformationThread(
                GetCurrentThread(),
                IO_PRIORITY,
                (&LOW as *const u32).cast(),
                std::mem::size_of::<u32>() as u32,
            );
        }
    }
}

#[cfg(not(windows))]
mod sys {
    use super::Pace;
    use std::path::Path;

    pub(super) struct View {
        pub(super) len: u64,
    }

    impl View {
        pub(super) fn of(_: &Path, _: u64) -> Option<View> {
            None
        }

        pub(super) fn bring(&self, _: u64, _: u64) {}
    }

    pub(super) fn ease_thread(_: Pace) {}
}

#[cfg(test)]
mod tests;
