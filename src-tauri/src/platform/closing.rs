use super::windows::{process_alive, process_image, process_parents};
use std::collections::HashSet;
use std::io;
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::ExitStatusExt;
use std::process::{Child, ExitStatus};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{
    CloseHandle, FILETIME, HANDLE, HWND, LPARAM, WAIT_OBJECT_0, WPARAM,
};
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JobObjectBasicProcessIdList,
    JobObjectExtendedLimitInformation, QueryInformationJobObject, SetInformationJobObject,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_BREAKAWAY_OK,
};
use windows_sys::Win32::System::Threading::{
    GetExitCodeProcess, GetProcessIoCounters, GetProcessTimes, OpenProcess, TerminateProcess,
    WaitForSingleObject, IO_COUNTERS, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
    PROCESS_TERMINATE,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClassNameW, GetWindow, GetWindowThreadProcessId, IsHungAppWindow,
    IsWindowVisible, PostMessageW, GW_OWNER, WM_APP, WM_CLOSE,
};

const STEP: Duration = Duration::from_millis(100);
const NO_WINDOW: Duration = Duration::from_secs(1);
const NOT_A_GAME: Duration = Duration::from_secs(3);
const FROZEN: Duration = Duration::from_secs(3);
const ANSWER: Duration = Duration::from_secs(8);
const SAVE_AND_EXIT: Duration = Duration::from_secs(14);
const NATIVE_SAVES: Duration = Duration::from_secs(20);
const STILL_WRITING: Duration = Duration::from_secs(20);
const WRITE_PAUSE: Duration = Duration::from_secs(2);
const WRITE_LEAST: u64 = 64 << 10;
const MENU_OPENS: Duration = Duration::from_millis(600);
const ENDING: Duration = Duration::from_secs(10);

const SAVE_AND_EXIT_WINDOW: &str = "SafeExitMsgClass";
const SAVE_AND_EXIT_CONFIRM: u32 = WM_APP + 13;

const SCRIPT_HOSTS: [&str; 9] = [
    "cmd.exe",
    "powershell.exe",
    "pwsh.exe",
    "python.exe",
    "pythonw.exe",
    "py.exe",
    "bash.exe",
    "sh.exe",
    "wscript.exe",
];

const NOT_THE_GAMES: [&str; 12] = [
    "chrome.exe",
    "msedge.exe",
    "firefox.exe",
    "brave.exe",
    "opera.exe",
    "vivaldi.exe",
    "arc.exe",
    "zen.exe",
    "discord.exe",
    "steam.exe",
    "explorer.exe",
    "conhost.exe",
];

struct Held(isize);

impl Held {
    fn raw(&self) -> HANDLE {
        self.0 as HANDLE
    }

    fn open(pid: u32, rights: u32) -> Option<Held> {
        let handle = unsafe { OpenProcess(rights, 0, pid) };
        (!handle.is_null()).then_some(Held(handle as isize))
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.raw()) };
    }
}

fn file_name(pid: u32) -> Option<String> {
    Some(
        process_image(pid)?
            .file_name()?
            .to_string_lossy()
            .to_lowercase(),
    )
}

fn is_native_game(pid: u32) -> bool {
    process_image(pid).is_some_and(|image| crate::native_engine::is_game(&image))
}

fn born(pid: u32) -> Option<u64> {
    let held = Held::open(pid, PROCESS_QUERY_LIMITED_INFORMATION)?;
    let zero = FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    };
    let (mut made, mut ended, mut kernel, mut user) = (zero, zero, zero, zero);
    let read =
        unsafe { GetProcessTimes(held.raw(), &mut made, &mut ended, &mut kernel, &mut user) } != 0;
    read.then(|| (u64::from(made.dwHighDateTime) << 32) | u64::from(made.dwLowDateTime))
}

fn written(pid: u32) -> u64 {
    let Some(held) = Held::open(pid, PROCESS_QUERY_LIMITED_INFORMATION) else {
        return 0;
    };
    let mut counters: IO_COUNTERS = unsafe { std::mem::zeroed() };
    if unsafe { GetProcessIoCounters(held.raw(), &mut counters) } == 0 {
        return 0;
    }
    counters.WriteTransferCount
}

fn end(pid: u32) {
    if let Some(held) = Held::open(pid, PROCESS_TERMINATE) {
        unsafe { TerminateProcess(held.raw(), 1) };
    }
}

fn tree(root: u32) -> Vec<u32> {
    let all = process_parents();
    let mut found = Vec::new();
    if process_alive(root) {
        found.push(root);
    }
    let mut look = vec![root];
    while let Some(parent) = look.pop() {
        let since = born(parent);
        for &(pid, above) in &all {
            if above != parent || pid == 0 || pid == parent || found.contains(&pid) {
                continue;
            }
            if since.is_some_and(|since| born(pid).is_some_and(|at| at < since)) {
                continue;
            }
            found.push(pid);
            look.push(pid);
        }
    }
    found
}

struct Windows {
    of: HashSet<u32>,
    open: Vec<(HWND, u32)>,
    saver: Option<HWND>,
}

unsafe extern "system" fn each(hwnd: HWND, found: LPARAM) -> i32 {
    let found = &mut *(found as *mut Windows);
    let mut pid = 0u32;
    GetWindowThreadProcessId(hwnd, &mut pid);
    if !found.of.contains(&pid) {
        return 1;
    }
    let mut name = [0u16; 64];
    let length = GetClassNameW(hwnd, name.as_mut_ptr(), name.len() as i32).max(0) as usize;
    if String::from_utf16_lossy(&name[..length]) == SAVE_AND_EXIT_WINDOW {
        found.saver = Some(hwnd);
    } else if IsWindowVisible(hwnd) != 0 && GetWindow(hwnd, GW_OWNER).is_null() {
        found.open.push((hwnd, pid));
    }
    1
}

fn windows_of(members: &[u32]) -> Windows {
    let mut found = Windows {
        of: members.iter().copied().collect(),
        open: Vec::new(),
        saver: None,
    };
    unsafe { EnumWindows(Some(each), &raw mut found as LPARAM) };
    found
}

struct Group {
    root: u32,
    name: String,
    job: Option<Held>,
    closing: AtomicBool,
    hurry: AtomicBool,
    stuck: AtomicBool,
}

static GROUPS: Mutex<Vec<Arc<Group>>> = Mutex::new(Vec::new());

fn groups() -> std::sync::MutexGuard<'static, Vec<Arc<Group>>> {
    GROUPS.lock().unwrap_or_else(PoisonError::into_inner)
}

fn job_with(child: &Child) -> Option<Held> {
    unsafe {
        let handle = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        if handle.is_null() {
            return None;
        }
        let job = Held(handle as isize);
        let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_BREAKAWAY_OK;
        let set = SetInformationJobObject(
            handle,
            JobObjectExtendedLimitInformation,
            (&raw const info).cast(),
            std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
        );
        (set != 0 && AssignProcessToJobObject(handle, child.as_raw_handle().cast()) != 0)
            .then_some(job)
    }
}

impl Group {
    fn new(root: u32, job: Option<Held>) -> Group {
        Group {
            root,
            name: file_name(root).unwrap_or_default(),
            job,
            closing: AtomicBool::new(false),
            hurry: AtomicBool::new(false),
            stuck: AtomicBool::new(false),
        }
    }

    fn members(&self) -> Vec<u32> {
        let Some(job) = &self.job else {
            return tree(self.root);
        };
        let mut list = vec![0usize; 1025];
        let read = unsafe {
            QueryInformationJobObject(
                job.raw(),
                JobObjectBasicProcessIdList,
                list.as_mut_ptr().cast(),
                std::mem::size_of_val(list.as_slice()) as u32,
                std::ptr::null_mut(),
            )
        };
        if read == 0 {
            return tree(self.root);
        }
        let count = (list[0] >> 32).min(list.len() - 1);
        list[1..=count].iter().map(|pid| *pid as u32).collect()
    }

    fn ours(&self) -> Vec<u32> {
        self.members()
            .into_iter()
            .filter(|pid| {
                *pid == self.root
                    || file_name(*pid).is_none_or(|name| !NOT_THE_GAMES.contains(&name.as_str()))
            })
            .collect()
    }

    fn heir(&self) -> Option<u32> {
        let left: Vec<u32> = self
            .ours()
            .into_iter()
            .filter(|pid| *pid != self.root)
            .collect();
        let again = |pid: &u32| file_name(*pid).is_some_and(|name| name == self.name);
        if let Some(pid) = left.iter().copied().find(again) {
            return Some(pid);
        }
        let shown = windows_of(&left).open;
        shown.first().map(|(_, pid)| *pid).or_else(|| {
            SCRIPT_HOSTS
                .contains(&self.name.as_str())
                .then(|| left.first().copied())
                .flatten()
        })
    }

    fn end_all(&self) {
        let started = Instant::now();
        loop {
            let left = self.ours();
            if left.is_empty() {
                return;
            }
            if started.elapsed() >= ENDING {
                self.stuck.store(true, Ordering::Relaxed);
                return;
            }
            left.into_iter().for_each(end);
            std::thread::sleep(STEP);
        }
    }

    fn close(&self) {
        let started = Instant::now();
        let mut asked: HashSet<isize> = HashSet::new();
        let mut asked_at: Option<Instant> = None;
        let mut confirmed = false;
        let mut wrote = (Instant::now(), 0u64);
        let mut native = false;
        loop {
            let members = self.ours();
            if members.is_empty() {
                return;
            }
            let seen = windows_of(&members);
            for (hwnd, pid) in &seen.open {
                if asked.insert(*hwnd as isize) {
                    native |= is_native_game(*pid) && unsafe { IsHungAppWindow(*hwnd) } == 0;
                    unsafe { PostMessageW(*hwnd, WM_CLOSE, 0 as WPARAM, 0) };
                    asked_at.get_or_insert_with(Instant::now);
                }
            }
            if let (Some(saver), Some(at), false) = (seen.saver, asked_at, confirmed) {
                if at.elapsed() >= MENU_OPENS {
                    unsafe { PostMessageW(saver, SAVE_AND_EXIT_CONFIRM, 0, 0) };
                    confirmed = true;
                }
            }
            if self.hurry.load(Ordering::Relaxed) {
                break;
            }
            let bytes: u64 = members.iter().map(|pid| written(*pid)).sum();
            if bytes >= wrote.1 + WRITE_LEAST {
                wrote = (Instant::now(), bytes);
            }
            let waited = asked_at.map_or(started.elapsed(), |at| at.elapsed());
            let frozen = seen
                .open
                .iter()
                .any(|(hwnd, _)| unsafe { IsHungAppWindow(*hwnd) } != 0);
            let limit = match asked_at {
                None if self.job.is_none() => NOT_A_GAME,
                None => NO_WINDOW,
                Some(_) if native => NATIVE_SAVES,
                Some(_) if frozen => FROZEN,
                Some(_) if confirmed => SAVE_AND_EXIT,
                Some(_) => ANSWER,
            };
            let writing = asked_at.is_some()
                && waited < STILL_WRITING
                && started.elapsed() > WRITE_PAUSE
                && wrote.0.elapsed() < WRITE_PAUSE;
            if waited >= limit && !writing {
                break;
            }
            std::thread::sleep(STEP);
        }
        self.end_all();
    }
}

fn close_in_background(group: Arc<Group>) {
    if group.closing.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(move || {
        group.close();
        group.closing.store(false, Ordering::SeqCst);
        groups().retain(|known| !Arc::ptr_eq(known, &group) || known.job.is_some());
    });
}

fn group_of(pid: u32) -> Arc<Group> {
    let mut known = groups();
    let found = known
        .iter()
        .find(|group| group.root == pid || group.members().contains(&pid));
    if let Some(group) = found {
        return group.clone();
    }
    let group = Arc::new(Group::new(pid, None));
    known.push(group.clone());
    group
}

pub(super) fn stop_program(pid: u32) {
    close_in_background(group_of(pid));
}

pub(super) fn native_game_of(root: u32, shown: &dyn Fn(u32) -> bool) -> Option<u32> {
    let known = groups().iter().find(|group| group.root == root).cloned();
    known
        .map_or_else(|| tree(root), |group| group.members())
        .into_iter()
        .filter(|pid| *pid != root && is_native_game(*pid) && shown(*pid))
        .max_by_key(|pid| born(*pid))
}

pub(super) fn end_program(pid: u32) {
    let group = group_of(pid);
    group.hurry.store(true, Ordering::Relaxed);
    close_in_background(group);
}

pub(super) struct Playing(Arc<Group>);

impl Drop for Playing {
    fn drop(&mut self) {
        groups().retain(|known| !Arc::ptr_eq(known, &self.0));
    }
}

fn not_ended() -> io::Error {
    io::Error::other("Windows did not let DVR end it")
}

impl Playing {
    pub(super) fn of(child: &Child) -> Playing {
        let group = Arc::new(Group::new(child.id(), job_with(child)));
        groups().push(group.clone());
        Playing(group)
    }

    pub(super) fn wait(&self, child: &mut Child) -> io::Result<ExitStatus> {
        loop {
            unsafe {
                WaitForSingleObject(child.as_raw_handle().cast(), STEP.as_millis() as u32);
            }
            if let Some(status) = child.try_wait()? {
                return Ok(status);
            }
            if self.0.stuck.load(Ordering::Relaxed) {
                return Err(not_ended());
            }
        }
    }

    pub(super) fn heir(&self) -> Option<u32> {
        self.0.heir()
    }

    pub(super) fn wait_for(&self, pid: u32) -> io::Result<ExitStatus> {
        let rights = PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION;
        let Some(held) = Held::open(pid, rights) else {
            return Ok(ExitStatus::from_raw(0));
        };
        loop {
            let ended = unsafe { WaitForSingleObject(held.raw(), STEP.as_millis() as u32) };
            if ended == WAIT_OBJECT_0 {
                let mut code = 0u32;
                unsafe { GetExitCodeProcess(held.raw(), &mut code) };
                return Ok(ExitStatus::from_raw(code));
            }
            if self.0.stuck.load(Ordering::Relaxed) {
                return Err(not_ended());
            }
        }
    }

    pub(super) fn end_rest(&self) {
        self.0.end_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Write};
    use std::process::{Command, Stdio};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW,
        PostQuitMessage, RegisterClassW, ShowWindow, MSG, SW_SHOWNOACTIVATE, WM_DESTROY, WNDCLASSW,
        WS_OVERLAPPEDWINDOW, WS_POPUP,
    };

    const MODE: &str = "DVR_STOP_TEST_MODE";
    const NATIVE: &str = "DVR_STOP_TEST_NATIVE";
    const HELPER: &str = "platform::closing::tests::a_small_program_for_these_tests";

    fn say(line: &str) {
        let mut out = std::io::stdout();
        let _ = writeln!(out, "{line}");
        let _ = out.flush();
    }

    fn mode() -> String {
        std::env::var(MODE).unwrap_or_default()
    }

    fn helper(mode: &str) -> Command {
        let mut c = Command::new(std::env::current_exe().unwrap());
        c.args([HELPER, "--exact", "--nocapture", "--test-threads=1"]);
        c.env(MODE, mode);
        c
    }

    unsafe extern "system" fn answers(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM) -> isize {
        match message {
            WM_CLOSE if mode() == "ignores" => 0,
            WM_CLOSE if mode() == "menu" => {
                say("menu opened");
                0
            }
            WM_CLOSE if mode() == "saves slowly" => {
                say("asked to close");
                std::thread::sleep(Duration::from_secs(9));
                say("saved");
                DestroyWindow(hwnd);
                0
            }
            WM_CLOSE => {
                say("asked to close");
                DestroyWindow(hwnd);
                0
            }
            SAVE_AND_EXIT_CONFIRM => {
                say("saved and closing");
                PostQuitMessage(0);
                0
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(hwnd, message, w, l),
        }
    }

    fn window(class: &str, shown: bool) {
        let wide: Vec<u16> = class.encode_utf16().chain([0]).collect();
        unsafe {
            let mut kind: WNDCLASSW = std::mem::zeroed();
            kind.lpfnWndProc = Some(answers);
            kind.lpszClassName = wide.as_ptr();
            RegisterClassW(&kind);
            let style = if shown { WS_OVERLAPPEDWINDOW } else { WS_POPUP };
            let hwnd = CreateWindowExW(
                0,
                wide.as_ptr(),
                wide.as_ptr(),
                style,
                20,
                20,
                240,
                120,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null(),
            );
            if shown {
                ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            }
        }
    }

    #[test]
    fn a_small_program_for_these_tests() {
        let forever = || loop {
            std::thread::sleep(Duration::from_secs(60));
        };
        match mode().as_str() {
            "" => return,
            "silent" => {
                say("ready");
                forever();
            }
            "again" => {
                helper("closes").spawn().unwrap();
                std::process::exit(0);
            }
            "plays natively" => {
                let game = std::path::PathBuf::from(std::env::var(NATIVE).unwrap());
                let mut c = Command::new(game);
                c.args([HELPER, "--exact", "--nocapture", "--test-threads=1"]);
                c.env(MODE, "saves slowly");
                let _ = c.spawn().unwrap().wait();
                std::process::exit(0);
            }
            "leaves a helper" => {
                let mut c = Command::new("cmd");
                c.args(["/D", "/C", "ping -n 120 127.0.0.1 >nul"]);
                c.spawn().unwrap();
                say("ready");
                std::process::exit(0);
            }
            "menu" => {
                window("DvrStopTest", true);
                window(SAVE_AND_EXIT_WINDOW, false);
            }
            _ => window("DvrStopTest", true),
        }
        say("ready");
        unsafe {
            let mut message: MSG = std::mem::zeroed();
            while GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) > 0 {
                DispatchMessageW(&message);
            }
        }
        std::process::exit(0);
    }

    struct Run {
        child: Child,
        playing: Playing,
        lines: std::sync::mpsc::Receiver<String>,
    }

    fn start(mode: &str) -> Run {
        start_with(helper(mode))
    }

    fn start_with(mut program: Command) -> Run {
        let mut child = program.stdout(Stdio::piped()).spawn().unwrap();
        let playing = Playing::of(&child);
        let out = BufReader::new(child.stdout.take().unwrap());
        let (send, lines) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            for line in out.lines().map_while(Result::ok) {
                let _ = send.send(line);
            }
        });
        let run = Run {
            child,
            playing,
            lines,
        };
        run.until("ready");
        run
    }

    impl Run {
        fn until(&self, wanted: &str) {
            let started = Instant::now();
            while started.elapsed() < Duration::from_secs(20) {
                if self
                    .lines
                    .recv_timeout(Duration::from_secs(20))
                    .is_ok_and(|line| line.contains(wanted))
                {
                    return;
                }
            }
            panic!("the program never said {wanted}");
        }

        fn ended_in(&mut self) -> Duration {
            let started = Instant::now();
            self.playing.wait(&mut self.child).unwrap();
            started.elapsed()
        }
    }

    impl Drop for Run {
        fn drop(&mut self) {
            self.playing.end_rest();
        }
    }

    #[test]
    fn a_game_that_answers_is_closed_by_its_own_window() {
        let mut run = start("closes");
        stop_program(run.child.id());
        assert!(run.ended_in() < Duration::from_secs(3));
        run.until("asked to close");
    }

    #[test]
    fn a_program_without_a_window_is_ended_at_once() {
        let mut run = start("silent");
        stop_program(run.child.id());
        assert!(run.ended_in() < Duration::from_secs(4));
    }

    #[test]
    fn a_window_that_ignores_the_request_is_ended_by_the_second_press() {
        let mut run = start("ignores");
        stop_program(run.child.id());
        std::thread::sleep(Duration::from_millis(700));
        assert!(run.child.try_wait().unwrap().is_none());
        end_program(run.child.id());
        assert!(run.ended_in() < Duration::from_secs(3));
    }

    #[test]
    fn a_save_and_exit_menu_is_answered_with_save() {
        let mut run = start("menu");
        stop_program(run.child.id());
        run.until("menu opened");
        run.until("saved and closing");
        assert!(run.ended_in() < Duration::from_secs(3));
    }

    #[test]
    fn a_game_that_starts_itself_again_is_followed_and_stopped() {
        let mut run = start("again");
        run.playing.wait(&mut run.child).unwrap();
        let next = run.playing.heir().expect("the new game");
        assert_ne!(next, run.child.id());
        stop_program(run.child.id());
        assert!(run.playing.wait_for(next).unwrap().success());
        run.until("asked to close");
        assert!(run.playing.heir().is_none());
    }

    #[test]
    fn the_native_engines_game_is_found_asked_and_given_time_to_save() {
        let me = std::env::current_exe().unwrap();
        let dir = me.with_file_name(format!("dvr-native-stop-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let game = dir.join(crate::native_engine::MANDYS_GAME);
        if std::fs::hard_link(&me, &game).is_err() {
            std::fs::copy(&me, &game).unwrap();
        }
        let mut program = helper("plays natively");
        program.env(NATIVE, &game);
        let mut run = start_with(program);
        let root = run.child.id();
        let found = native_game_of(root, &|_| true).expect("the game below the port's program");
        assert_ne!(found, root);
        assert_eq!(native_game_of(root, &|_| false), None);
        stop_program(found);
        run.until("asked to close");
        run.until("saved");
        run.playing.wait(&mut run.child).unwrap();
        let since = Instant::now();
        while !run.playing.0.ours().is_empty() {
            assert!(since.elapsed() < ENDING, "the game is still there");
            std::thread::sleep(STEP);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_leftover_helper_is_not_the_game_and_can_be_ended() {
        let mut run = start("leaves a helper");
        run.playing.wait(&mut run.child).unwrap();
        assert!(run.playing.heir().is_none());
        assert!(!run.playing.0.ours().is_empty());
        run.playing.end_rest();
        assert!(run.playing.0.ours().is_empty());
    }
}
