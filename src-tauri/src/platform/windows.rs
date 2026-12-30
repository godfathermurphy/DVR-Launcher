use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};

pub(crate) fn is_reparse_point(metadata: &std::fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    metadata.file_attributes() & 0x400 != 0
}

pub(super) fn create_junction(
    target: &std::path::Path,
    link: &std::path::Path,
) -> Result<(), String> {
    let mut c = Command::new(super::system_tool("cmd.exe"));
    let native = |path: &std::path::Path| path.components().collect::<PathBuf>();
    c.args(["/D", "/C", "mklink", "/J"])
        .arg(native(link))
        .arg(native(target));
    hide_window(&mut c);
    let out = c.output().map_err(|error| error.to_string())?;
    if out.status.success() && link.is_dir() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_owned())
    }
}

pub(super) const GIT_SYSTEM_CERTIFICATES: [&str; 2] = ["-c", "http.sslBackend=schannel"];

pub(super) fn hide_window(c: &mut Command) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    c.creation_flags(CREATE_NO_WINDOW);
}

pub(super) fn open_url(url: &str) -> Result<(), String> {
    use windows_sys::Win32::Foundation::GetLastError;
    use windows_sys::Win32::System::Com::{
        CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE,
    };
    use windows_sys::Win32::UI::Shell::{
        ShellExecuteExW, SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{AllowSetForegroundWindow, SW_SHOWNORMAL};
    const ASFW_ANY: u32 = u32::MAX;
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (verb, file) = (wide("open"), wide(url));
    std::thread::spawn(move || unsafe {
        let com = CoInitializeEx(
            std::ptr::null(),
            (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as u32,
        );
        AllowSetForegroundWindow(ASFW_ANY);
        let mut info: SHELLEXECUTEINFOW = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
        info.fMask = SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI;
        info.lpVerb = verb.as_ptr();
        info.lpFile = file.as_ptr();
        info.nShow = SW_SHOWNORMAL;
        let opened = ShellExecuteExW(&mut info) != 0;
        let error = GetLastError();
        let code = info.hInstApp as isize;
        if com >= 0 {
            CoUninitialize();
        }
        if opened {
            Ok(())
        } else {
            Err(format!(
                "ShellExecuteEx error {code} ({})",
                std::io::Error::from_raw_os_error(error as i32)
            ))
        }
    })
    .join()
    .unwrap_or_else(|_| Err("ShellExecute stopped".to_string()))
}

pub(super) fn commit_charge() -> Option<super::CommitCharge> {
    use windows_sys::Win32::System::ProcessStatus::{GetPerformanceInfo, PERFORMANCE_INFORMATION};
    let mut info: PERFORMANCE_INFORMATION = unsafe { std::mem::zeroed() };
    let size = std::mem::size_of::<PERFORMANCE_INFORMATION>() as u32;
    info.cb = size;
    if unsafe { GetPerformanceInfo(&mut info, size) } == 0 {
        return None;
    }
    super::commit_from_pages(info.CommitLimit, info.CommitTotal, info.PageSize)
}

fn image_of(handle: windows_sys::Win32::Foundation::HANDLE) -> Option<std::path::PathBuf> {
    use windows_sys::Win32::System::Threading::{QueryFullProcessImageNameW, PROCESS_NAME_WIN32};
    let mut buf = vec![0u16; 1024];
    let mut len = buf.len() as u32;
    let ok = unsafe {
        QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut len)
    };
    (ok != 0).then(|| std::path::PathBuf::from(String::from_utf16_lossy(&buf[..len as usize])))
}

fn file_description(path: &Path) -> String {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{
        GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
    };
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let size = unsafe { GetFileVersionInfoSizeW(wide.as_ptr(), std::ptr::null_mut()) };
    if size == 0 {
        return String::new();
    }
    let mut data = vec![0u8; size as usize];
    if unsafe { GetFileVersionInfoW(wide.as_ptr(), 0, size, data.as_mut_ptr().cast()) } == 0 {
        return String::new();
    }
    let query = |what: &str| -> Option<(*const u8, u32)> {
        let key: Vec<u16> = what.encode_utf16().chain(Some(0)).collect();
        let mut ptr: *mut core::ffi::c_void = std::ptr::null_mut();
        let mut len = 0u32;
        let ok = unsafe { VerQueryValueW(data.as_ptr().cast(), key.as_ptr(), &mut ptr, &mut len) };
        (ok != 0 && !ptr.is_null() && len > 0).then_some((ptr as *const u8, len))
    };
    let Some((ptr, len)) = query("\\VarFileInfo\\Translation") else {
        return String::new();
    };
    if len < 4 {
        return String::new();
    }
    let pair = unsafe { std::slice::from_raw_parts(ptr as *const u16, 2) };
    let key = format!(
        "\\StringFileInfo\\{:04x}{:04x}\\FileDescription",
        pair[0], pair[1]
    );
    match query(&key) {
        Some((ptr, len)) => {
            let text = unsafe { std::slice::from_raw_parts(ptr as *const u16, len as usize) };
            String::from_utf16_lossy(text)
                .trim_end_matches('\0')
                .to_owned()
        }
        None => String::new(),
    }
}

struct Eased {
    pid: u32,
    image: std::path::PathBuf,
    name: String,
    class: Option<u32>,
    memory: Option<u32>,
}

fn ease(
    keep: &std::collections::HashSet<u32>,
    seen: &mut std::collections::HashSet<u32>,
    heard: &std::collections::HashSet<String>,
) -> Vec<Eased> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::ProcessStatus::K32EnumProcesses;
    use windows_sys::Win32::System::Threading::{
        GetPriorityClass, GetProcessInformation, OpenProcess, ProcessMemoryPriority,
        SetPriorityClass, SetProcessInformation, BELOW_NORMAL_PRIORITY_CLASS,
        MEMORY_PRIORITY_BELOW_NORMAL, MEMORY_PRIORITY_INFORMATION, NORMAL_PRIORITY_CLASS,
        PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_INFORMATION,
    };
    let mut pids = vec![0u32; 8192];
    let mut bytes = 0u32;
    let listed = unsafe {
        K32EnumProcesses(
            pids.as_mut_ptr(),
            (pids.len() * std::mem::size_of::<u32>()) as u32,
            &mut bytes,
        )
    };
    if listed == 0 {
        return Vec::new();
    }
    let count = (bytes as usize / std::mem::size_of::<u32>()).min(pids.len());
    let mut eased = Vec::new();
    for &pid in &pids[..count] {
        if pid <= 4 || keep.contains(&pid) || !seen.insert(pid) {
            continue;
        }
        unsafe {
            let handle = OpenProcess(
                PROCESS_SET_INFORMATION | PROCESS_QUERY_LIMITED_INFORMATION,
                0,
                pid,
            );
            if handle.is_null() {
                continue;
            }
            let Some(image) = image_of(handle) else {
                CloseHandle(handle);
                continue;
            };
            let name = image
                .file_stem()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            if heard.contains(&name.to_ascii_lowercase())
                || super::play_kind(&name, &file_description(&image)) == super::PlayKind::Leave
            {
                CloseHandle(handle);
                continue;
            }
            let mut class = None;
            let was = GetPriorityClass(handle);
            if was == NORMAL_PRIORITY_CLASS
                && SetPriorityClass(handle, BELOW_NORMAL_PRIORITY_CLASS) != 0
            {
                class = Some(was);
            }
            let mut memory = MEMORY_PRIORITY_INFORMATION { MemoryPriority: 0 };
            let had_memory = GetProcessInformation(
                handle,
                ProcessMemoryPriority,
                (&mut memory as *mut MEMORY_PRIORITY_INFORMATION).cast(),
                std::mem::size_of::<MEMORY_PRIORITY_INFORMATION>() as u32,
            ) != 0;
            let lower = MEMORY_PRIORITY_INFORMATION {
                MemoryPriority: MEMORY_PRIORITY_BELOW_NORMAL,
            };
            let memory = (had_memory
                && memory.MemoryPriority > MEMORY_PRIORITY_BELOW_NORMAL
                && SetProcessInformation(
                    handle,
                    ProcessMemoryPriority,
                    (&lower as *const MEMORY_PRIORITY_INFORMATION).cast(),
                    std::mem::size_of::<MEMORY_PRIORITY_INFORMATION>() as u32,
                ) != 0)
                .then_some(memory.MemoryPriority);
            CloseHandle(handle);
            if class.is_some() || memory.is_some() {
                eased.push(Eased {
                    pid,
                    image,
                    name,
                    class,
                    memory,
                });
            }
        }
    }
    eased
}

fn restore(eased: &[Eased]) -> usize {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{
        OpenProcess, ProcessMemoryPriority, SetPriorityClass, SetProcessInformation,
        MEMORY_PRIORITY_INFORMATION, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_INFORMATION,
    };
    let mut back = 0;
    for e in eased {
        unsafe {
            let handle = OpenProcess(
                PROCESS_SET_INFORMATION | PROCESS_QUERY_LIMITED_INFORMATION,
                0,
                e.pid,
            );
            if handle.is_null() {
                continue;
            }
            if image_of(handle).as_deref() != Some(e.image.as_path()) {
                CloseHandle(handle);
                continue;
            }
            if let Some(priority) = e.memory {
                let memory = MEMORY_PRIORITY_INFORMATION {
                    MemoryPriority: priority,
                };
                SetProcessInformation(
                    handle,
                    ProcessMemoryPriority,
                    (&memory as *const MEMORY_PRIORITY_INFORMATION).cast(),
                    std::mem::size_of::<MEMORY_PRIORITY_INFORMATION>() as u32,
                );
            }
            if let Some(class) = e.class {
                SetPriorityClass(handle, class);
            }
            CloseHandle(handle);
            back += 1;
        }
    }
    back
}

fn names_of(eased: &[Eased]) -> String {
    let mut names: Vec<&str> = eased.iter().map(|e| e.name.as_str()).collect();
    names.sort_unstable();
    names.dedup();
    names.join(", ")
}

fn foreground_pid() -> Option<u32> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, GetWindowThreadProcessId,
    };
    unsafe {
        let window = GetForegroundWindow();
        if window.is_null() {
            return None;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(window, &mut pid);
        (pid != 0).then_some(pid)
    }
}

fn step_back(pids: &std::collections::HashSet<u32>, done: &[Eased]) -> Vec<Eased> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{
        GetPriorityClass, OpenProcess, SetPriorityClass, BELOW_NORMAL_PRIORITY_CLASS,
        NORMAL_PRIORITY_CLASS, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_INFORMATION,
    };
    let mut stepped = Vec::new();
    for &pid in pids {
        if done.iter().any(|e| e.pid == pid) {
            continue;
        }
        unsafe {
            let handle = OpenProcess(
                PROCESS_SET_INFORMATION | PROCESS_QUERY_LIMITED_INFORMATION,
                0,
                pid,
            );
            if handle.is_null() {
                continue;
            }
            if let Some(image) = image_of(handle) {
                if GetPriorityClass(handle) == NORMAL_PRIORITY_CLASS
                    && SetPriorityClass(handle, BELOW_NORMAL_PRIORITY_CLASS) != 0
                {
                    let name = image
                        .file_stem()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    stepped.push(Eased {
                        pid,
                        image,
                        name,
                        class: Some(NORMAL_PRIORITY_CLASS),
                        memory: None,
                    });
                }
            }
            CloseHandle(handle);
        }
    }
    stepped
}

fn sounding_pids() -> windows::core::Result<Vec<u32>> {
    use windows::core::Interface;
    use windows::Win32::Media::Audio::{
        eAll, AudioSessionStateActive, IAudioSessionControl2, IAudioSessionManager2,
        IMMDeviceEnumerator, MMDeviceEnumerator, DEVICE_STATE_ACTIVE,
    };
    use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};
    let mut pids = Vec::new();
    unsafe {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let devices = enumerator.EnumAudioEndpoints(eAll, DEVICE_STATE_ACTIVE)?;
        for i in 0..devices.GetCount()? {
            let Ok(manager) = devices
                .Item(i)
                .and_then(|d| d.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None))
            else {
                continue;
            };
            let Ok(sessions) = manager.GetSessionEnumerator() else {
                continue;
            };
            for j in 0..sessions.GetCount().unwrap_or(0) {
                let Ok(control) = sessions
                    .GetSession(j)
                    .and_then(|c| c.cast::<IAudioSessionControl2>())
                else {
                    continue;
                };
                if control.GetState().ok() != Some(AudioSessionStateActive) {
                    continue;
                }
                if let Ok(pid) = control.GetProcessId() {
                    if pid > 4 {
                        pids.push(pid);
                    }
                }
            }
        }
    }
    Ok(pids)
}

fn sounding() -> std::collections::HashSet<String> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
    let mut names = std::collections::HashSet::new();
    for pid in sounding_pids().unwrap_or_default() {
        unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if handle.is_null() {
                continue;
            }
            if let Some(name) = image_of(handle)
                .as_deref()
                .and_then(Path::file_stem)
                .map(|n| n.to_string_lossy().to_ascii_lowercase())
            {
                names.insert(name);
            }
            CloseHandle(handle);
        }
    }
    names
}

fn listed(names: &std::collections::HashSet<String>) -> String {
    let mut names: Vec<&str> = names.iter().map(String::as_str).collect();
    names.sort_unstable();
    if names.is_empty() {
        "none right now".to_owned()
    } else {
        names.join(", ")
    }
}

pub(super) fn play_mode(
    game: u32,
    alive: impl Fn() -> bool + Send + 'static,
    log: impl Fn(String) + Send + 'static,
) {
    std::thread::spawn(move || {
        use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};
        let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
        let tree_of = |game: u32| {
            let tree = parents();
            let mut keep = super::family_of(std::process::id(), &tree);
            let family = super::family_of(game, &tree);
            keep.extend(family.iter().copied());
            (family, keep)
        };
        let (mut family, mut keep) = tree_of(game);
        let mut eased: Vec<Eased> = Vec::new();
        let mut stepped = step_back(&family, &[]);
        let mut seen = std::collections::HashSet::new();
        let mut heard = sounding();
        let mut front = false;
        let mut said = false;
        let mut away = 0u32;
        let mut tick = 0u32;
        while alive() {
            tick += 1;
            if tick % 5 == 0 {
                (family, keep) = tree_of(game);
                let more = step_back(&family, &stepped);
                stepped.extend(more);
                let new: Vec<String> = sounding().difference(&heard).cloned().collect();
                if !new.is_empty() {
                    heard.extend(new);
                    let (back, stay): (Vec<Eased>, Vec<Eased>) = eased
                        .into_iter()
                        .partition(|e| heard.contains(&e.name.to_ascii_lowercase()));
                    eased = stay;
                    if !back.is_empty() {
                        restore(&back);
                        log(format!(
                            "Play mode: {} started playing sound, so it is back to normal until the game closes.",
                            names_of(&back)
                        ));
                    }
                }
            }
            let now = foreground_pid().is_some_and(|pid| family.contains(&pid));
            if now && !front {
                eased.extend(ease(&keep, &mut seen, &heard));
                if !said {
                    said = true;
                    log(format!(
                        "Play mode: while the game is in front, {} programs give it room ({}). The game itself runs one step below normal for as long as it runs, in front or not: it still gets the whole processor whenever nothing else needs it, and sound, voice chat and every other program get their small share the moment they ask, so nothing crackles. Programs playing sound ({}) and audio, voice chat, streaming, music, controller and system programs are never touched. The moment you switch to another program everything is back to normal, and play mode comes back with the game.",
                        eased.len(),
                        names_of(&eased),
                        listed(&heard)
                    ));
                }
            } else if !now && front {
                restore(&eased);
                eased.clear();
                seen.clear();
                away += 1;
            } else if now && tick % 30 == 0 {
                eased.extend(ease(&keep, &mut seen, &heard));
            }
            front = now;
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
        restore(&stepped);
        let back = restore(&eased);
        if com {
            unsafe { CoUninitialize() };
        }
        log(format!(
            "Play mode: the game closed and every program is as it was ({back} put back now; you switched away from the game {away} times, and each time everything went back at once)."
        ));
    });
}

pub(super) fn boost_program(pid: u32) {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{
        OpenProcess, ProcessPowerThrottling, SetPriorityClass, SetProcessInformation,
        ABOVE_NORMAL_PRIORITY_CLASS, PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
        PROCESS_POWER_THROTTLING_STATE, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_INFORMATION,
    };
    unsafe {
        let handle = OpenProcess(
            PROCESS_SET_INFORMATION | PROCESS_QUERY_LIMITED_INFORMATION,
            0,
            pid,
        );
        if handle.is_null() {
            return;
        }
        SetPriorityClass(handle, ABOVE_NORMAL_PRIORITY_CLASS);
        let state = PROCESS_POWER_THROTTLING_STATE {
            Version: 1,
            ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
            StateMask: 0,
        };
        SetProcessInformation(
            handle,
            ProcessPowerThrottling,
            (&state as *const PROCESS_POWER_THROTTLING_STATE).cast(),
            std::mem::size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
        );
        CloseHandle(handle);
    }
}

pub(super) fn lift_idle_workers(parent: u32) -> usize {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{
        GetPriorityClass, OpenProcess, ProcessPowerThrottling, SetPriorityClass,
        SetProcessInformation, BELOW_NORMAL_PRIORITY_CLASS, IDLE_PRIORITY_CLASS,
        PROCESS_POWER_THROTTLING_EXECUTION_SPEED, PROCESS_POWER_THROTTLING_STATE,
        PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_INFORMATION,
    };
    let mut lifted = 0;
    for (pid, _) in process_parents()
        .into_iter()
        .filter(|&(pid, of)| of == parent && pid != parent)
    {
        unsafe {
            let handle = OpenProcess(
                PROCESS_SET_INFORMATION | PROCESS_QUERY_LIMITED_INFORMATION,
                0,
                pid,
            );
            if handle.is_null() {
                continue;
            }
            if GetPriorityClass(handle) == IDLE_PRIORITY_CLASS
                && SetPriorityClass(handle, BELOW_NORMAL_PRIORITY_CLASS) != 0
            {
                let state = PROCESS_POWER_THROTTLING_STATE {
                    Version: 1,
                    ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
                    StateMask: 0,
                };
                SetProcessInformation(
                    handle,
                    ProcessPowerThrottling,
                    (&state as *const PROCESS_POWER_THROTTLING_STATE).cast(),
                    std::mem::size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
                );
                lifted += 1;
            }
            CloseHandle(handle);
        }
    }
    lifted
}

pub(super) struct Awake;

pub(super) fn keep_awake() -> Awake {
    use windows_sys::Win32::System::Power::{
        SetThreadExecutionState, ES_CONTINUOUS, ES_SYSTEM_REQUIRED,
    };
    unsafe {
        SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED);
    }
    Awake
}

impl Drop for Awake {
    fn drop(&mut self) {
        use windows_sys::Win32::System::Power::{SetThreadExecutionState, ES_CONTINUOUS};
        unsafe {
            SetThreadExecutionState(ES_CONTINUOUS);
        }
    }
}

pub(super) fn trim_other_programs() -> usize {
    trim_programs(&|_| true)
}

pub(super) fn trim_quiet_programs() -> usize {
    use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};
    let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
    let heard = sounding();
    if com {
        unsafe { CoUninitialize() };
    }
    trim_programs(&|image| {
        let Some(image) = image else {
            return false;
        };
        let name = image
            .file_stem()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        !heard.contains(&name.to_ascii_lowercase())
            && super::play_kind(&name, &file_description(image)) == super::PlayKind::Background
    })
}

fn trim_programs(wanted: &dyn Fn(Option<&Path>) -> bool) -> usize {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::ProcessStatus::{K32EmptyWorkingSet, K32EnumProcesses};
    use windows_sys::Win32::System::Threading::{
        OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_QUOTA,
    };
    let mut pids = vec![0u32; 8192];
    let mut bytes = 0u32;
    let listed = unsafe {
        K32EnumProcesses(
            pids.as_mut_ptr(),
            (pids.len() * std::mem::size_of::<u32>()) as u32,
            &mut bytes,
        )
    };
    if listed == 0 {
        return 0;
    }
    let count = (bytes as usize / std::mem::size_of::<u32>()).min(pids.len());
    let mine = super::family_of(std::process::id(), &parents());
    let mut trimmed = 0;
    for &pid in &pids[..count] {
        if pid <= 4 || mine.contains(&pid) {
            continue;
        }
        unsafe {
            let handle = OpenProcess(
                PROCESS_SET_QUOTA | PROCESS_QUERY_LIMITED_INFORMATION,
                0,
                pid,
            );
            if handle.is_null() {
                continue;
            }
            let asked = wanted(image_of(handle).as_deref());
            if asked && K32EmptyWorkingSet(handle) != 0 {
                trimmed += 1;
            }
            CloseHandle(handle);
        }
    }
    trimmed
}

fn parents() -> Vec<(u32, u32)> {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    let mut out = Vec::new();
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            return out;
        }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut more = Process32FirstW(snapshot, &mut entry) != 0;
        while more {
            out.push((entry.th32ProcessID, entry.th32ParentProcessID));
            more = Process32NextW(snapshot, &mut entry) != 0;
        }
        CloseHandle(snapshot);
    }
    out
}

pub(super) fn physical_memory() -> Option<(u64, u64)> {
    use windows_sys::Win32::System::ProcessStatus::{GetPerformanceInfo, PERFORMANCE_INFORMATION};
    let mut info: PERFORMANCE_INFORMATION = unsafe { std::mem::zeroed() };
    let size = std::mem::size_of::<PERFORMANCE_INFORMATION>() as u32;
    info.cb = size;
    if unsafe { GetPerformanceInfo(&mut info, size) } == 0 {
        return None;
    }
    let page = info.PageSize as u64;
    Some((
        info.PhysicalTotal as u64 * page,
        info.PhysicalAvailable as u64 * page,
    ))
}

pub(super) fn hardware_report(cards: &[String]) -> serde_json::Value {
    use serde_json::{json, Value};
    let cpu_key = r"HARDWARE\DESCRIPTION\System\CentralProcessor\0";
    let os_key = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    let bios_key = r"HARDWARE\DESCRIPTION\System\BIOS";
    let text = |key: &str, value: &str| {
        registry_string(true, key, Some(value))
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
    };
    let build = text(os_key, "CurrentBuildNumber").or_else(|| text(os_key, "CurrentBuild"));
    let version = build.as_ref().map(|build| {
        format!(
            "{}.{}.{build}",
            registry_dword(true, os_key, "CurrentMajorVersionNumber").unwrap_or(10),
            registry_dword(true, os_key, "CurrentMinorVersionNumber").unwrap_or(0)
        )
    });
    let firmware = crate::system::smbios(&firmware_table());
    let board = match (
        text(bios_key, "BaseBoardManufacturer"),
        text(bios_key, "BaseBoardProduct"),
    ) {
        (None, None) => firmware["board"].clone(),
        (maker, product) => Value::from(
            format!(
                "{} {}",
                maker.unwrap_or_default(),
                product.unwrap_or_default()
            )
            .trim(),
        ),
    };
    let (physical, logical) = processor_counts();
    let logical = logical.or_else(|| {
        std::thread::available_parallelism()
            .ok()
            .and_then(|n| u32::try_from(n.get()).ok())
    });
    let (ram, installed) = memory_bytes();
    let present =
        |name: &str| cards.is_empty() || cards.iter().any(|c| c.eq_ignore_ascii_case(name));
    let adapters: Vec<_> = display_adapters()
        .into_iter()
        .filter(|(name, _, _)| present(name))
        .collect();
    let names: Vec<String> = if cards.is_empty() {
        adapters.iter().map(|(name, _, _)| name.clone()).collect()
    } else {
        cards.to_vec()
    };
    json!({
        "gpus": names,
        "adapters": adapters
            .iter()
            .filter_map(|(desc, _, bytes)| bytes.map(|b| json!({ "desc": desc, "bytes": b as f64 })))
            .collect::<Vec<_>>(),
        "drivers": adapters
            .iter()
            .filter_map(|(name, version, _)| version.as_ref().map(|v| json!({ "name": name, "version": v })))
            .collect::<Vec<_>>(),
        "ram": ram,
        "installed": installed,
        "cpu": text(cpu_key, "ProcessorNameString"),
        "cpu_cores": logical,
        "physical": physical.map_or_else(|| firmware["physical"].clone(), Value::from),
        "mhz": registry_dword(true, cpu_key, "~MHz")
            .filter(|mhz| *mhz > 0)
            .map_or_else(|| firmware["mhz"].clone(), Value::from),
        "build": build,
        "version": version,
        "mem": firmware["mem"].clone(),
        "disks": disks(),
        "screen": screen_mode().map_or(Value::Null, |(w, h, hz)| json!({ "w": w, "h": h, "hz": hz })),
        "board": board,
    })
}

fn registry_raw(key: &str, value: &str) -> Option<Vec<u8>> {
    use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_ANY};
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (subkey, name) = (wide(key), wide(value));
    let mut buffer = vec![0u8; 64];
    let mut bytes = buffer.len() as u32;
    let read = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            subkey.as_ptr(),
            name.as_ptr(),
            RRF_RT_ANY,
            std::ptr::null_mut(),
            buffer.as_mut_ptr().cast(),
            &mut bytes,
        )
    };
    (read == 0).then(|| {
        buffer.truncate((bytes as usize).min(64));
        buffer
    })
}

fn display_adapters() -> Vec<(String, Option<String>, Option<u64>)> {
    let class = r"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}";
    (0..32)
        .filter_map(|n| {
            let key = format!(r"{class}\{n:04}");
            let desc = registry_string(true, &key, Some("DriverDesc"))?
                .trim()
                .to_owned();
            if desc.is_empty() {
                return None;
            }
            let version = registry_string(true, &key, Some("DriverVersion"))
                .map(|v| v.trim().to_owned())
                .filter(|v| !v.is_empty());
            let bytes = registry_raw(&key, "HardwareInformation.qwMemorySize")
                .and_then(|raw| crate::system::registry_number(&raw))
                .or_else(|| {
                    registry_raw(&key, "HardwareInformation.MemorySize")
                        .and_then(|raw| crate::system::registry_number(&raw))
                });
            Some((desc, version, bytes))
        })
        .collect()
}

fn firmware_table() -> Vec<u8> {
    use windows_sys::Win32::System::SystemInformation::{GetSystemFirmwareTable, RSMB};
    let size = unsafe { GetSystemFirmwareTable(RSMB, 0, std::ptr::null_mut(), 0) };
    if size == 0 {
        return Vec::new();
    }
    let mut buffer = vec![0u8; size as usize];
    let got = unsafe { GetSystemFirmwareTable(RSMB, 0, buffer.as_mut_ptr(), size) };
    buffer.truncate(if got <= size { got as usize } else { 0 });
    buffer
}

pub(super) fn processor_records() -> Vec<u8> {
    use windows_sys::Win32::System::SystemInformation::{
        GetLogicalProcessorInformationEx, RelationProcessorCore,
    };
    let mut len = 0u32;
    unsafe {
        GetLogicalProcessorInformationEx(RelationProcessorCore, std::ptr::null_mut(), &mut len)
    };
    if len == 0 {
        return Vec::new();
    }
    let mut buffer = vec![0u64; (len as usize).div_ceil(8)];
    let ok = unsafe {
        GetLogicalProcessorInformationEx(
            RelationProcessorCore,
            buffer.as_mut_ptr().cast(),
            &mut len,
        )
    };
    if ok == 0 {
        return Vec::new();
    }
    buffer
        .iter()
        .flat_map(|word| word.to_ne_bytes())
        .take(len as usize)
        .collect()
}

fn processor_counts() -> (Option<u32>, Option<u32>) {
    crate::system::core_counts(&processor_records())
}

fn memory_bytes() -> (Option<f64>, Option<f64>) {
    use windows_sys::Win32::System::SystemInformation::{
        GetPhysicallyInstalledSystemMemory, GlobalMemoryStatusEx, MEMORYSTATUSEX,
    };
    let mut kb = 0u64;
    let installed = (unsafe { GetPhysicallyInstalledSystemMemory(&mut kb) } != 0 && kb > 0)
        .then_some(kb as f64 * 1024.0);
    let mut status: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    status.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
    let total = (unsafe { GlobalMemoryStatusEx(&mut status) } != 0 && status.ullTotalPhys > 0)
        .then_some(status.ullTotalPhys as f64);
    (total, installed)
}

pub(crate) fn display_names() -> Vec<String> {
    use windows_sys::Win32::Graphics::Gdi::{
        EnumDisplayDevicesW, DISPLAY_DEVICEW, DISPLAY_DEVICE_ATTACHED_TO_DESKTOP,
    };
    let mut names: Vec<String> = (0..64)
        .map_while(|index| unsafe {
            let mut found: DISPLAY_DEVICEW = std::mem::zeroed();
            found.cb = std::mem::size_of::<DISPLAY_DEVICEW>() as u32;
            (EnumDisplayDevicesW(std::ptr::null(), index, &mut found, 0) != 0).then_some(found)
        })
        .filter(|found| found.StateFlags & DISPLAY_DEVICE_ATTACHED_TO_DESKTOP != 0)
        .map(|found| {
            let end = found
                .DeviceName
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(found.DeviceName.len());
            String::from_utf16_lossy(&found.DeviceName[..end])
        })
        .collect();
    names.sort();
    names
}

fn screen_mode() -> Option<(u32, u32, u32)> {
    use windows_sys::Win32::Graphics::Gdi::{
        EnumDisplaySettingsW, DEVMODEW, ENUM_CURRENT_SETTINGS,
    };
    let mode = unsafe {
        let mut mode: DEVMODEW = std::mem::zeroed();
        mode.dmSize = std::mem::size_of::<DEVMODEW>() as u16;
        (EnumDisplaySettingsW(std::ptr::null(), ENUM_CURRENT_SETTINGS, &mut mode) != 0)
            .then_some(mode)
    }?;
    let (width, height) = (mode.dmPelsWidth, mode.dmPelsHeight);
    (width > 0 && height > 0).then_some((width, height, mode.dmDisplayFrequency))
}

fn disks() -> Vec<serde_json::Value> {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Storage::FileSystem::{
        CreateFileW, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
    };
    use windows_sys::Win32::System::IO::DeviceIoControl;
    const QUERY_PROPERTY: u32 = 0x002D_1400;
    const DEVICE: u32 = 0;
    const SEEK_PENALTY: u32 = 7;
    let mut found = Vec::new();
    for number in 0..32 {
        let path: Vec<u16> = format!(r"\\.\PhysicalDrive{number}")
            .encode_utf16()
            .chain([0])
            .collect();
        let handle = unsafe {
            CreateFileW(
                path.as_ptr(),
                0,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                std::ptr::null(),
                OPEN_EXISTING,
                0,
                std::ptr::null_mut(),
            )
        };
        if handle == INVALID_HANDLE_VALUE || handle.is_null() {
            continue;
        }
        let query = |property: u32, out: &mut [u8]| -> Option<usize> {
            let mut input = [0u8; 12];
            input[..4].copy_from_slice(&property.to_le_bytes());
            let mut returned = 0u32;
            let ok = unsafe {
                DeviceIoControl(
                    handle,
                    QUERY_PROPERTY,
                    input.as_ptr().cast(),
                    input.len() as u32,
                    out.as_mut_ptr().cast(),
                    out.len() as u32,
                    &mut returned,
                    std::ptr::null_mut(),
                )
            };
            (ok != 0).then_some((returned as usize).min(out.len()))
        };
        let mut device = vec![0u8; 1024];
        let described = query(DEVICE, &mut device);
        let mut seek = [0u8; 12];
        let penalty = query(SEEK_PENALTY, &mut seek)
            .filter(|n| *n >= 9)
            .map(|_| seek[8] != 0);
        unsafe { CloseHandle(handle) };
        if let Some(disk) =
            described.and_then(|len| crate::system::disk_from_descriptor(&device[..len], penalty))
        {
            found.push(disk);
        }
    }
    found
}

pub(super) fn file_signer(path: &Path) -> Result<String, String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
    use windows_sys::Win32::Security::WinTrust::{
        WinVerifyTrust, WINTRUST_ACTION_GENERIC_VERIFY_V2, WINTRUST_DATA, WINTRUST_DATA_0,
        WINTRUST_FILE_INFO, WTD_CACHE_ONLY_URL_RETRIEVAL, WTD_CHOICE_FILE, WTD_REVOKE_NONE,
        WTD_STATEACTION_CLOSE, WTD_STATEACTION_VERIFY, WTD_UI_NONE,
    };
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    let mut file = WINTRUST_FILE_INFO {
        cbStruct: std::mem::size_of::<WINTRUST_FILE_INFO>() as u32,
        pcwszFilePath: wide.as_ptr(),
        hFile: std::ptr::null_mut(),
        pgKnownSubject: std::ptr::null_mut(),
    };
    let mut data: WINTRUST_DATA = unsafe { std::mem::zeroed() };
    data.cbStruct = std::mem::size_of::<WINTRUST_DATA>() as u32;
    data.dwUIChoice = WTD_UI_NONE;
    data.fdwRevocationChecks = WTD_REVOKE_NONE;
    data.dwUnionChoice = WTD_CHOICE_FILE;
    data.Anonymous = WINTRUST_DATA_0 { pFile: &mut file };
    data.dwStateAction = WTD_STATEACTION_VERIFY;
    data.dwProvFlags = WTD_CACHE_ONLY_URL_RETRIEVAL;
    let mut action = WINTRUST_ACTION_GENERIC_VERIFY_V2;
    let status = unsafe {
        WinVerifyTrust(
            INVALID_HANDLE_VALUE,
            &mut action,
            (&mut data as *mut WINTRUST_DATA).cast(),
        )
    };
    let name = if status == 0 {
        unsafe { signer_name(data.hWVTStateData) }
    } else {
        None
    };
    data.dwStateAction = WTD_STATEACTION_CLOSE;
    unsafe {
        WinVerifyTrust(
            INVALID_HANDLE_VALUE,
            &mut action,
            (&mut data as *mut WINTRUST_DATA).cast(),
        )
    };
    match (status, name) {
        (0, Some(name)) => Ok(name),
        (0, None) => Err("UnknownError".into()),
        (code, _) => Err(trust_status(code as u32).into()),
    }
}

unsafe fn signer_name(state: windows_sys::Win32::Foundation::HANDLE) -> Option<String> {
    use windows_sys::Win32::Security::Cryptography::{
        CertGetNameStringW, CERT_NAME_SIMPLE_DISPLAY_TYPE,
    };
    use windows_sys::Win32::Security::WinTrust::{
        WTHelperGetProvSignerFromChain, WTHelperProvDataFromStateData,
    };
    let data = WTHelperProvDataFromStateData(state);
    if data.is_null() {
        return None;
    }
    let signer = WTHelperGetProvSignerFromChain(data, 0, 0, 0);
    if signer.is_null() || (*signer).csCertChain == 0 || (*signer).pasCertChain.is_null() {
        return None;
    }
    let cert = (*(*signer).pasCertChain).pCert;
    if cert.is_null() {
        return None;
    }
    let mut name = [0u16; 256];
    let n = CertGetNameStringW(
        cert,
        CERT_NAME_SIMPLE_DISPLAY_TYPE,
        0,
        std::ptr::null(),
        name.as_mut_ptr(),
        name.len() as u32,
    ) as usize;
    (n > 1).then(|| String::from_utf16_lossy(&name[..n - 1]))
}

fn trust_status(code: u32) -> &'static str {
    match code {
        0x800B_0100 => "NotSigned",
        0x8009_6010 | 0x8009_6019 => "HashMismatch",
        0x800B_0109 | 0x800B_0111 | 0x800B_010F => "NotTrusted",
        0x800B_0101 => "Expired",
        0x800B_010C => "Revoked",
        _ => "UnknownError",
    }
}

pub(super) fn primary_screen() -> Option<(u32, u32)> {
    use windows_sys::Win32::Graphics::Gdi::{
        EnumDisplaySettingsW, DEVMODEW, ENUM_CURRENT_SETTINGS,
    };
    let mode = unsafe {
        let mut mode: DEVMODEW = std::mem::zeroed();
        mode.dmSize = std::mem::size_of::<DEVMODEW>() as u16;
        (EnumDisplaySettingsW(std::ptr::null(), ENUM_CURRENT_SETTINGS, &mut mode) != 0)
            .then_some(mode)
    }?;
    let (width, height) = (mode.dmPelsWidth, mode.dmPelsHeight);
    (width > 0 && height > 0).then_some((width, height))
}

pub(super) fn free_bytes(dir: &Path) -> Option<u64> {
    room(&dir.components().take(2).collect::<PathBuf>()).map(|(free, _)| free)
}

fn room(root: &Path) -> Option<(u64, u64)> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let wide: Vec<u16> = root.as_os_str().encode_wide().chain([0]).collect();
    let (mut free, mut total) = (0u64, 0u64);
    let ok =
        unsafe { GetDiskFreeSpaceExW(wide.as_ptr(), &mut free, &mut total, std::ptr::null_mut()) };
    (ok != 0).then_some((free, total))
}

fn spins(root: &str) -> Option<bool> {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Storage::FileSystem::{
        CreateFileW, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
    };
    use windows_sys::Win32::System::IO::DeviceIoControl;
    const QUERY_PROPERTY: u32 = 0x002D_1400;
    const SEEK_PENALTY: u32 = 7;
    let device: Vec<u16> = format!(r"\\.\{}", root.trim_end_matches('\\'))
        .encode_utf16()
        .chain([0])
        .collect();
    let handle = unsafe {
        CreateFileW(
            device.as_ptr(),
            0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            std::ptr::null(),
            OPEN_EXISTING,
            0,
            std::ptr::null_mut(),
        )
    };
    if handle == INVALID_HANDLE_VALUE || handle.is_null() {
        return None;
    }
    let mut query = [0u8; 12];
    query[..4].copy_from_slice(&SEEK_PENALTY.to_le_bytes());
    let (mut out, mut returned) = ([0u8; 12], 0u32);
    let ok = unsafe {
        DeviceIoControl(
            handle,
            QUERY_PROPERTY,
            query.as_ptr().cast(),
            query.len() as u32,
            out.as_mut_ptr().cast(),
            out.len() as u32,
            &mut returned,
            std::ptr::null_mut(),
        )
    };
    unsafe { CloseHandle(handle) };
    (ok != 0 && returned >= 9).then_some(out[8] != 0)
}

pub(super) fn on_hdd(path: &Path) -> bool {
    use std::path::{Component, Prefix};
    let Some(Component::Prefix(prefix)) = path.components().next() else {
        return false;
    };
    match prefix.kind() {
        Prefix::Disk(letter) | Prefix::VerbatimDisk(letter) => {
            spins(&format!("{}:\\", letter as char)) == Some(true)
        }
        _ => false,
    }
}

fn volume_name(root: &str) -> Option<String> {
    use windows_sys::Win32::Storage::FileSystem::GetVolumeInformationW;
    let wide: Vec<u16> = root.encode_utf16().chain([0]).collect();
    let mut name = [0u16; 261];
    let ok = unsafe {
        GetVolumeInformationW(
            wide.as_ptr(),
            name.as_mut_ptr(),
            name.len() as u32,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            0,
        )
    };
    let end = name.iter().position(|c| *c == 0).unwrap_or(0);
    let text = String::from_utf16_lossy(&name[..end]).trim().to_owned();
    (ok != 0 && !text.is_empty()).then_some(text)
}

pub(super) fn drives() -> Vec<crate::places::Drive> {
    use windows_sys::Win32::Storage::FileSystem::GetDriveTypeW;
    let system = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
    (b'A'..=b'Z')
        .map(|letter| format!("{}:\\", letter as char))
        .filter(|root| {
            let wide: Vec<u16> = root.encode_utf16().chain([0]).collect();
            matches!(unsafe { GetDriveTypeW(wide.as_ptr()) }, 2 | 3)
        })
        .filter_map(|root| {
            let (free, total) = room(Path::new(&root))?;
            Some(crate::places::Drive {
                name: volume_name(&root),
                free,
                total,
                media: spins(&root).map(|spins| if spins { "HDD" } else { "SSD" }),
                system: root.trim_end_matches('\\').eq_ignore_ascii_case(&system),
                folder: Path::new(&root)
                    .join(crate::brand::FOLDER)
                    .display()
                    .to_string(),
                root,
            })
        })
        .collect()
}

pub(super) fn run_setup(program: &Path, arguments: &str) -> Result<i32, crate::elevation::NotRun> {
    use std::os::windows::process::CommandExt;
    let mut direct = Command::new(program);
    direct.raw_arg(arguments);
    match direct.status() {
        Ok(status) => Ok(status.code().unwrap_or(-1)),
        Err(error) if error.raw_os_error() == Some(740) => run_as_administrator(program, arguments),
        Err(error) => Err(crate::elevation::not_started(&error)),
    }
}

pub(super) fn run_as_administrator(
    program: &Path,
    arguments: &str,
) -> Result<i32, crate::elevation::NotRun> {
    shell_runas(
        program.as_os_str(),
        std::ffi::OsStr::new(arguments),
        None,
        |_| {},
    )
    .map(|status| status.code().unwrap_or(-1))
}

pub(super) fn run_elevated(
    c: &Command,
    started: impl FnOnce(u32),
) -> Result<std::process::ExitStatus, crate::elevation::NotRun> {
    let arguments: Vec<String> = c
        .get_args()
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    shell_runas(
        c.get_program(),
        std::ffi::OsStr::new(&command_line(&arguments)),
        c.get_current_dir(),
        started,
    )
}

fn shell_runas(
    program: &std::ffi::OsStr,
    parameters: &std::ffi::OsStr,
    directory: Option<&Path>,
    started: impl FnOnce(u32),
) -> Result<std::process::ExitStatus, crate::elevation::NotRun> {
    use crate::elevation::NotRun;
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::process::ExitStatusExt;
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError};
    use windows_sys::Win32::System::Com::{
        CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE,
    };
    use windows_sys::Win32::System::Threading::{
        GetExitCodeProcess, GetProcessId, WaitForSingleObject, INFINITE,
    };
    use windows_sys::Win32::UI::Shell::{
        ShellExecuteExW, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let wide = |s: &OsStr| s.encode_wide().chain([0]).collect::<Vec<u16>>();
    let verb = wide(OsStr::new("runas"));
    let file = wide(program);
    let parameters = wide(parameters);
    let directory = directory.map(|dir| wide(dir.as_os_str()));
    let mut info: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
    info.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC;
    info.lpVerb = verb.as_ptr();
    info.lpFile = file.as_ptr();
    info.lpParameters = parameters.as_ptr();
    info.lpDirectory = directory
        .as_ref()
        .map_or(std::ptr::null(), |dir| dir.as_ptr());
    info.nShow = SW_SHOWNORMAL;
    let (ok, error) = unsafe {
        let com = CoInitializeEx(
            std::ptr::null(),
            (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as u32,
        );
        let ok = ShellExecuteExW(&mut info) != 0;
        let error = GetLastError();
        if com >= 0 {
            CoUninitialize();
        }
        (ok, error)
    };
    if !ok {
        let code = error as i32;
        return Err(crate::elevation::not_run(code, || {
            std::io::Error::from_raw_os_error(code).to_string()
        }));
    }
    let process = info.hProcess;
    if process.is_null() {
        return Err(NotRun::Failed(
            "Windows started the program but gave no handle to wait on.".into(),
        ));
    }
    let code = unsafe {
        started(GetProcessId(process));
        WaitForSingleObject(process, INFINITE);
        let mut code = 0u32;
        let read = GetExitCodeProcess(process, &mut code) != 0;
        CloseHandle(process);
        read.then_some(code)
    };
    let code =
        code.ok_or_else(|| NotRun::Failed("Could not read the program's exit code.".into()))?;
    Ok(std::process::ExitStatus::from_raw(code))
}

pub(super) fn command_line(arguments: &[String]) -> String {
    arguments
        .iter()
        .map(|arg| {
            if !arg.is_empty() && !arg.contains([' ', '\t', '"']) {
                return arg.clone();
            }
            let mut quoted = String::from('"');
            let mut backslashes = 0;
            for ch in arg.chars() {
                match ch {
                    '\\' => backslashes += 1,
                    '"' => {
                        quoted.push_str(&"\\".repeat(backslashes * 2 + 1));
                        quoted.push('"');
                        backslashes = 0;
                    }
                    _ => {
                        quoted.push_str(&"\\".repeat(backslashes));
                        quoted.push(ch);
                        backslashes = 0;
                    }
                }
            }
            quoted.push_str(&"\\".repeat(backslashes * 2));
            quoted.push('"');
            quoted
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn folder_prefix(dir: &Path) -> String {
    format!("{}\\", dir.display().to_string().trim_end_matches('\\'))
}

const UNDER_FOLDER: &str = "Get-Process | Where-Object { $_.Path -and $_.Path.StartsWith($env:DVR_FOLDER, [StringComparison]::OrdinalIgnoreCase) }";

pub(super) fn stop_programs_under(dir: &Path) {
    let script = format!("{UNDER_FOLDER} | Stop-Process -Force -ErrorAction SilentlyContinue");
    let mut c = Command::new(super::system_tool(r"WindowsPowerShell\v1.0\powershell.exe"));
    c.args(["-NoProfile", "-NonInteractive", "-Command", &script]);
    c.env("DVR_FOLDER", folder_prefix(dir));
    hide_window(&mut c);
    let _ = c.status();
}

fn running_images() -> Option<Vec<std::path::PathBuf>> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::ProcessStatus::K32EnumProcesses;
    use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
    let mut pids = vec![0u32; 16_384];
    let mut bytes = 0u32;
    let listed = unsafe {
        K32EnumProcesses(
            pids.as_mut_ptr(),
            (pids.len() * std::mem::size_of::<u32>()) as u32,
            &mut bytes,
        )
    };
    if listed == 0 {
        return None;
    }
    let count = (bytes as usize / std::mem::size_of::<u32>()).min(pids.len());
    let images = pids[..count]
        .iter()
        .filter(|pid| **pid > 4)
        .filter_map(|pid| unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, *pid);
            if handle.is_null() {
                return None;
            }
            let image = image_of(handle);
            CloseHandle(handle);
            image
        })
        .collect();
    Some(images)
}

pub(super) fn running_of(programs: &[String]) -> Option<String> {
    let images = running_images()?;
    let names: Vec<String> = images
        .iter()
        .filter_map(|image| image.file_name())
        .map(|name| name.to_string_lossy().to_lowercase())
        .collect();
    programs
        .iter()
        .find(|program| names.contains(&program.to_lowercase()))
        .cloned()
}

pub(super) fn programs_running_under(dir: &Path) -> bool {
    let Some(images) = running_images() else {
        return true;
    };
    let low = |path: &Path| path.to_string_lossy().replace('/', "\\").to_lowercase();
    let mut under = vec![low(Path::new(&folder_prefix(dir)))];
    if let Ok(real) = std::fs::canonicalize(dir) {
        let real = low(Path::new(&folder_prefix(&real)));
        let real = match real.strip_prefix(r"\\?\unc\") {
            Some(share) => format!(r"\\{share}"),
            None => real.strip_prefix(r"\\?\").unwrap_or(&real).to_owned(),
        };
        under.push(real);
    }
    images
        .iter()
        .map(|image| low(image))
        .any(|image| under.iter().any(|prefix| image.starts_with(prefix)))
}

#[cfg(test)]
mod running_tests {
    use super::*;

    #[test]
    fn a_program_is_found_by_its_folder_and_by_a_link_to_it() {
        let exe = std::env::current_exe().unwrap();
        let home = exe.parent().unwrap();
        assert!(programs_running_under(home));
        assert!(programs_running_under(Path::new(
            &home.display().to_string().replace('\\', "/").to_uppercase()
        )));
        let dir = std::env::temp_dir().join(format!("dvr-running-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert!(!programs_running_under(&dir));
        let link = dir.join("link");
        create_junction(home, &link).unwrap();
        assert!(programs_running_under(&link));
        std::fs::remove_dir(&link).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(!programs_running_under(&dir));
    }
}

pub(super) struct KillJob(windows_sys::Win32::Foundation::HANDLE);

impl KillJob {
    pub(super) fn of(child: &std::process::Child) -> Option<KillJob> {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::System::JobObjects::{
            AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
            SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
            JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        };
        unsafe {
            let handle = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            if handle.is_null() {
                return None;
            }
            let job = KillJob(handle);
            let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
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

    pub(super) fn alive(&self) -> bool {
        use windows_sys::Win32::System::JobObjects::{
            JobObjectBasicAccountingInformation, QueryInformationJobObject,
            JOBOBJECT_BASIC_ACCOUNTING_INFORMATION,
        };
        unsafe {
            let mut info: JOBOBJECT_BASIC_ACCOUNTING_INFORMATION = std::mem::zeroed();
            let read = QueryInformationJobObject(
                self.0,
                JobObjectBasicAccountingInformation,
                (&raw mut info).cast(),
                std::mem::size_of::<JOBOBJECT_BASIC_ACCOUNTING_INFORMATION>() as u32,
                std::ptr::null_mut(),
            );
            read != 0 && info.ActiveProcesses > 0
        }
    }

    pub(super) fn end(&self) {
        unsafe {
            windows_sys::Win32::System::JobObjects::TerminateJobObject(self.0, 1);
        }
    }
}

impl Drop for KillJob {
    fn drop(&mut self) {
        unsafe {
            windows_sys::Win32::Foundation::CloseHandle(self.0);
        }
    }
}

pub(super) fn other_launcher_running(me: u32) -> Result<bool, String> {
    let mut command = Command::new(super::system_tool("tasklist.exe"));
    command.args(["/FI", "IMAGENAME eq DVR-Launcher.exe", "/FO", "CSV", "/NH"]);
    hide_window(&mut command);
    let output = command.output().map_err(|_| {
        "could not check whether DVR Launcher is running (tasklist failed), so Fix was not started"
            .to_string()
    })?;
    if !output.status.success() {
        return Err("could not check whether DVR Launcher is running (tasklist failed), so Fix was not started".into());
    }
    let text = String::from_utf8_lossy(&output.stdout);
    Ok(text
        .lines()
        .filter_map(|line| line.split(',').nth(1))
        .filter_map(|pid| pid.trim().trim_matches('"').parse::<u32>().ok())
        .any(|pid| pid != me))
}

pub(super) fn attach_console() {
    use windows_sys::Win32::Foundation::{GENERIC_READ, GENERIC_WRITE, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Storage::FileSystem::{
        CreateFileW, GetFileType, FILE_SHARE_READ, FILE_SHARE_WRITE, FILE_TYPE_UNKNOWN,
        OPEN_EXISTING,
    };
    use windows_sys::Win32::System::Console::{
        AttachConsole, GetStdHandle, SetStdHandle, ATTACH_PARENT_PROCESS, STD_ERROR_HANDLE,
        STD_HANDLE, STD_OUTPUT_HANDLE,
    };
    let missing = |id: STD_HANDLE| unsafe {
        let handle = GetStdHandle(id);
        handle.is_null()
            || handle == INVALID_HANDLE_VALUE
            || GetFileType(handle) == FILE_TYPE_UNKNOWN
    };
    let ids = [STD_OUTPUT_HANDLE, STD_ERROR_HANDLE];
    if !ids.iter().any(|&id| missing(id)) {
        return;
    }
    if unsafe { AttachConsole(ATTACH_PARENT_PROCESS) } == 0 {
        return;
    }
    let name: Vec<u16> = "CONOUT$".encode_utf16().chain([0]).collect();
    let console = unsafe {
        CreateFileW(
            name.as_ptr(),
            GENERIC_READ | GENERIC_WRITE,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            std::ptr::null(),
            OPEN_EXISTING,
            0,
            std::ptr::null_mut(),
        )
    };
    if console == INVALID_HANDLE_VALUE {
        return;
    }
    for id in ids {
        if missing(id) {
            unsafe { SetStdHandle(id, console) };
        }
    }
}

pub(super) fn game_search_roots() -> Vec<PathBuf> {
    use windows_sys::Win32::Storage::FileSystem::GetDriveTypeW;
    (b'C'..=b'Z')
        .map(|letter| format!("{}:\\", letter as char))
        .filter(|root| {
            let wide: Vec<u16> = root.encode_utf16().chain(std::iter::once(0)).collect();
            searchable_drive(unsafe { GetDriveTypeW(wide.as_ptr()) })
        })
        .map(PathBuf::from)
        .filter(|root| root.is_dir())
        .collect()
}

fn searchable_drive(kind: u32) -> bool {
    matches!(kind, 2 | 3 | 6)
}

pub(super) fn moved_folder_candidates(_saved: &Path, tail: &Path) -> Vec<PathBuf> {
    (b'A'..=b'Z')
        .map(|letter| PathBuf::from(format!("{}:\\", letter as char)))
        .map(|root| root.join(tail))
        .collect()
}

pub(super) fn drive_connected(dir: &Path) -> bool {
    match dir.components().next() {
        Some(Component::Prefix(_)) => dir.components().take(2).collect::<PathBuf>().exists(),
        _ => true,
    }
}

fn vs_roots() -> Vec<PathBuf> {
    fn env_path(var: &str) -> Option<PathBuf> {
        std::env::var_os(var).map(PathBuf::from)
    }
    let mut roots: Vec<PathBuf> = Vec::new();
    if let Some(pf86) = env_path("ProgramFiles(x86)") {
        let vswhere = pf86
            .join("Microsoft Visual Studio")
            .join("Installer")
            .join("vswhere.exe");
        if vswhere.is_file() {
            let mut c = Command::new(vswhere);
            c.args([
                "-all",
                "-prerelease",
                "-products",
                "*",
                "-property",
                "installationPath",
            ]);
            hide_window(&mut c);
            if let Ok(o) = c.output() {
                roots.extend(
                    String::from_utf8_lossy(&o.stdout)
                        .lines()
                        .map(str::trim)
                        .filter(|l| !l.is_empty())
                        .map(PathBuf::from),
                );
            }
        }
    }
    for base in [env_path("ProgramFiles"), env_path("ProgramFiles(x86)")]
        .into_iter()
        .flatten()
    {
        let vs = base.join("Microsoft Visual Studio");
        for year in std::fs::read_dir(&vs).into_iter().flatten().flatten() {
            for edition in std::fs::read_dir(year.path())
                .into_iter()
                .flatten()
                .flatten()
            {
                roots.push(edition.path());
            }
        }
    }
    roots
}

fn has_linker(root: &Path) -> bool {
    std::fs::read_dir(root.join("VC").join("Tools").join("MSVC"))
        .into_iter()
        .flatten()
        .flatten()
        .any(|v| msvc_version_ready(&v.path(), false))
}

fn msvc_version_ready(version: &Path, libraries: bool) -> bool {
    let linker = version
        .join("bin")
        .join("Hostx64")
        .join("x64")
        .join("link.exe");
    linker.is_file() && (!libraries || version.join("lib").join("x64").join("msvcrt.lib").is_file())
}

fn has_cpp_tools(root: &Path) -> bool {
    std::fs::read_dir(root.join("VC").join("Tools").join("MSVC"))
        .into_iter()
        .flatten()
        .flatten()
        .any(|v| msvc_version_ready(&v.path(), true))
}

fn windows_sdk_installed() -> bool {
    !sdk_versions_with_libs().is_empty()
}

fn sdk_versions_with_libs() -> Vec<String> {
    let registered = kits_root().map(|root| root.join("Lib"));
    let mut versions: Vec<String> = [
        std::env::var_os("ProgramFiles(x86)"),
        std::env::var_os("ProgramFiles"),
    ]
    .into_iter()
    .flatten()
    .map(|base| {
        PathBuf::from(base)
            .join("Windows Kits")
            .join("10")
            .join("Lib")
    })
    .chain(registered)
    .flat_map(|lib| std::fs::read_dir(lib).into_iter().flatten().flatten())
    .filter(|v| {
        let libs = v.path().join("um").join("x64");
        ["kernel32.lib", "dbghelp.lib"]
            .iter()
            .all(|lib| libs.join(lib).is_file())
    })
    .filter_map(|v| v.file_name().to_str().map(str::to_owned))
    .collect();
    newest_first(&mut versions);
    versions
}

fn newest_first(versions: &mut Vec<String>) {
    let key = |v: &String| -> Vec<u64> { v.split('.').map(|n| n.parse().unwrap_or(0)).collect() };
    versions.sort_by_key(|v| std::cmp::Reverse(key(v)));
    versions.dedup();
}

fn kits_root() -> Option<PathBuf> {
    let mut c = Command::new(super::system_tool("reg.exe"));
    c.args([
        "query",
        r"HKLM\SOFTWARE\Microsoft\Windows Kits\Installed Roots",
        "/v",
        "KitsRoot10",
    ]);
    hide_window(&mut c);
    let output = c.output().ok()?;
    kits_root_from(&String::from_utf8_lossy(&output.stdout))
}

fn kits_root_from(text: &str) -> Option<PathBuf> {
    text.lines().find_map(|line| {
        let (_, value) = line.trim().split_once("REG_SZ")?;
        line.trim()
            .starts_with("KitsRoot10")
            .then(|| PathBuf::from(value.trim()))
            .filter(|path| !path.as_os_str().is_empty())
    })
}

pub(super) fn build_tools_installed() -> bool {
    build_tools_missing().is_empty()
}

pub(super) fn build_tools_missing() -> Vec<&'static str> {
    let roots = vs_roots();
    let mut missing = Vec::new();
    if !roots.iter().any(|root| has_linker(root)) {
        missing.push("MSVC C++ x64/x86 build tools");
    } else if !roots.iter().any(|root| has_cpp_tools(root)) {
        missing.push("the C runtime libraries of the MSVC C++ x64/x86 build tools (msvcrt.lib)");
    }
    if !windows_sdk_installed() {
        missing.push("a Windows 11 SDK");
    } else if !developer_lib_links() {
        missing.push("the libraries of a Windows 11 SDK (kernel32.lib)");
    }
    missing
}

pub(super) fn build_tools_modify() -> Option<(PathBuf, String)> {
    let installer = PathBuf::from(std::env::var_os("ProgramFiles(x86)")?)
        .join("Microsoft Visual Studio")
        .join("Installer");
    let setup = ["setup.exe", "vs_installer.exe"]
        .into_iter()
        .map(|name| installer.join(name))
        .find(|path| path.is_file())?;
    let root = vs_roots()
        .into_iter()
        .find(|root| root.join("VC").is_dir() || root.join("Common7").is_dir())?;
    let major = vs_major(&root);
    Some((setup, modify_arguments(&root, major)))
}

fn vs_major(root: &Path) -> Option<u32> {
    let vswhere = PathBuf::from(std::env::var_os("ProgramFiles(x86)")?)
        .join("Microsoft Visual Studio")
        .join("Installer")
        .join("vswhere.exe");
    if !vswhere.is_file() {
        return None;
    }
    let mut c = Command::new(vswhere);
    c.arg("-path")
        .arg(root)
        .args(["-property", "installationVersion"]);
    hide_window(&mut c);
    let output = c.output().ok()?;
    major_of(&String::from_utf8_lossy(&output.stdout))
}

fn major_of(text: &str) -> Option<u32> {
    text.lines()
        .map(str::trim)
        .find(|line| !line.is_empty())?
        .split('.')
        .next()?
        .parse()
        .ok()
}

fn modify_arguments(root: &Path, major: Option<u32>) -> String {
    let version = |name: &str| root.components().any(|c| c.as_os_str() == name);
    let major = major.or(if version("2019") {
        Some(16)
    } else if version("18") {
        Some(18)
    } else {
        None
    });
    let sdk = match major {
        Some(v) if v <= 16 => "Microsoft.VisualStudio.Component.Windows10SDK.19041",
        Some(v) if v >= 18 => "Microsoft.VisualStudio.Component.Windows11SDK.26100",
        _ => "Microsoft.VisualStudio.Component.Windows11SDK.22621",
    };
    format!(
        "modify --installPath \"{}\" --add Microsoft.VisualStudio.Component.VC.Tools.x86.x64 --add {sdk} --passive --norestart",
        root.display()
    )
}

fn developer_lib_links() -> bool {
    let Some(vars) = msvc_env() else {
        return true;
    };
    let links = lib_has(lib_of(&vars), "kernel32.lib");
    if !links {
        forget_msvc_env();
    }
    links
}

pub(super) fn lib_has(lib: &str, file: &str) -> bool {
    lib.split(';')
        .map(str::trim)
        .filter(|dir| !dir.is_empty())
        .any(|dir| Path::new(dir).join(file).is_file())
}

fn vcvars(root: &Path) -> PathBuf {
    root.join("VC")
        .join("Auxiliary")
        .join("Build")
        .join("vcvars64.bat")
}

type MsvcEnv = Option<Vec<(String, String)>>;
static MSVC_ENV: std::sync::Mutex<Option<MsvcEnv>> = std::sync::Mutex::new(None);

pub(super) fn msvc_env() -> Option<Vec<(String, String)>> {
    let mut cached = MSVC_ENV.lock().unwrap();
    if let Some(env) = cached.as_ref() {
        return env.clone();
    }
    let roots: Vec<PathBuf> = vs_roots()
        .into_iter()
        .filter(|root| has_linker(root) && vcvars(root).is_file())
        .collect();
    let mut env = roots
        .iter()
        .find_map(|root| read_vcvars(&vcvars(root), None));
    if env
        .as_ref()
        .is_some_and(|vars| !lib_has(lib_of(vars), "kernel32.lib"))
    {
        let versions = sdk_versions_with_libs();
        if let Some(linking) = roots.iter().find_map(|root| {
            versions.iter().find_map(|version| {
                read_vcvars(&vcvars(root), Some(version))
                    .filter(|vars| lib_has(lib_of(vars), "kernel32.lib"))
            })
        }) {
            env = Some(linking);
        }
    }
    *cached = Some(env.clone());
    env
}

fn lib_of(vars: &[(String, String)]) -> &str {
    vars.iter()
        .find(|(key, _)| key.eq_ignore_ascii_case("LIB"))
        .map(|(_, value)| value.as_str())
        .unwrap_or("")
}

pub(super) fn forget_msvc_env() {
    *MSVC_ENV.lock().unwrap() = None;
}

fn read_vcvars(bat: &Path, sdk: Option<&str>) -> Option<Vec<(String, String)>> {
    use std::os::windows::process::CommandExt;
    let sdk = match sdk {
        Some(v) if !v.is_empty() && v.chars().all(|c| c.is_ascii_digit() || c == '.') => {
            format!(" {v}")
        }
        Some(_) => return None,
        None => String::new(),
    };
    let mut c = Command::new(super::system_tool("cmd.exe"));
    c.raw_arg(format!(
        "/d /c \"call \"{}\"{sdk} >nul && set\"",
        bat.display()
    ))
    .stdin(Stdio::null())
    .stderr(Stdio::null());
    hide_window(&mut c);
    let output = c.output().ok()?;
    if !output.status.success() {
        return None;
    }
    let vars: Vec<(String, String)> = String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| line.split_once('='))
        .filter(|(key, _)| !key.is_empty() && !key.starts_with('='))
        .map(|(key, value)| (key.to_string(), value.to_string()))
        .collect();
    (vars.iter().any(|(k, _)| k.eq_ignore_ascii_case("PATH"))).then_some(vars)
}

#[allow(dead_code)]
pub(super) fn silence(c: &mut Command) {
    c.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
}

pub(super) struct ProcessProbe {
    pid: u32,
    handle: windows_sys::Win32::Foundation::HANDLE,
    query: isize,
    counter: isize,
}

impl ProcessProbe {
    pub(super) fn new(pid: u32) -> Self {
        use windows_sys::Win32::System::Performance::{
            PdhAddEnglishCounterW, PdhCloseQuery, PdhOpenQueryW,
        };
        use windows_sys::Win32::System::Threading::{
            OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_VM_READ,
        };
        unsafe {
            let mut handle =
                OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ, 0, pid);
            if handle.is_null() {
                handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            }
            let (mut query, mut counter) = (0isize, 0isize);
            let path: Vec<u16> = "\\GPU Process Memory(*)\\Dedicated Usage"
                .encode_utf16()
                .chain(Some(0))
                .collect();
            if PdhOpenQueryW(std::ptr::null(), 0, &mut query) != 0 {
                query = 0;
            } else if PdhAddEnglishCounterW(query, path.as_ptr(), 0, &mut counter) != 0 {
                PdhCloseQuery(query);
                query = 0;
            }
            Self {
                pid,
                handle,
                query,
                counter,
            }
        }
    }

    pub(super) fn sample(&mut self) -> super::ProcessPeak {
        let tree = super::process_tree(self.pid, &process_parents());
        let mut ram = peak_working_set(self.handle);
        for pid in tree.iter().skip(1) {
            ram = ram.max(peak_working_set_of(*pid));
        }
        super::ProcessPeak {
            ram_bytes: ram,
            vram_bytes: super::gpu_memory_of(&tree, &self.gpu_memory()),
        }
    }

    fn gpu_memory(&self) -> Vec<(String, u64)> {
        use windows_sys::Win32::System::Performance::{
            PdhCollectQueryData, PdhGetFormattedCounterArrayW, PDH_FMT_COUNTERVALUE_ITEM_W,
            PDH_FMT_LARGE, PDH_MORE_DATA,
        };
        if self.query == 0 {
            return Vec::new();
        }
        unsafe {
            if PdhCollectQueryData(self.query) != 0 {
                return Vec::new();
            }
            let (mut size, mut count) = (0u32, 0u32);
            let status = PdhGetFormattedCounterArrayW(
                self.counter,
                PDH_FMT_LARGE,
                &mut size,
                &mut count,
                std::ptr::null_mut(),
            );
            if status != PDH_MORE_DATA || size == 0 {
                return Vec::new();
            }
            let mut buffer = vec![0u64; (size as usize).div_ceil(8)];
            let items = buffer.as_mut_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>();
            if PdhGetFormattedCounterArrayW(
                self.counter,
                PDH_FMT_LARGE,
                &mut size,
                &mut count,
                items,
            ) != 0
            {
                return Vec::new();
            }
            (0..count as usize)
                .filter_map(|i| {
                    let item = &*items.add(i);
                    if item.FmtValue.CStatus > 1 || item.szName.is_null() {
                        return None;
                    }
                    let mut len = 0;
                    while *item.szName.add(len) != 0 {
                        len += 1;
                    }
                    let name =
                        String::from_utf16_lossy(std::slice::from_raw_parts(item.szName, len));
                    let bytes = u64::try_from(item.FmtValue.Anonymous.largeValue).ok()?;
                    Some((name, bytes))
                })
                .collect()
        }
    }
}

impl Drop for ProcessProbe {
    fn drop(&mut self) {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Performance::PdhCloseQuery;
        unsafe {
            if !self.handle.is_null() {
                CloseHandle(self.handle);
            }
            if self.query != 0 {
                PdhCloseQuery(self.query);
            }
        }
    }
}

fn peak_working_set(handle: windows_sys::Win32::Foundation::HANDLE) -> Option<u64> {
    use windows_sys::Win32::System::ProcessStatus::{
        K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
    };
    if handle.is_null() {
        return None;
    }
    unsafe {
        let mut counters: PROCESS_MEMORY_COUNTERS = std::mem::zeroed();
        let size = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        counters.cb = size;
        (K32GetProcessMemoryInfo(handle, &mut counters, size) != 0)
            .then_some(counters.PeakWorkingSetSize as u64)
    }
}

fn peak_working_set_of(pid: u32) -> Option<u64> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{
        OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_VM_READ,
    };
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ, 0, pid);
        if handle.is_null() {
            return None;
        }
        let peak = peak_working_set(handle);
        CloseHandle(handle);
        peak
    }
}

pub(super) fn process_parents() -> Vec<(u32, u32)> {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    let mut out = Vec::new();
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE || snapshot.is_null() {
            return out;
        }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut more = Process32FirstW(snapshot, &mut entry) != 0;
        while more {
            out.push((entry.th32ProcessID, entry.th32ParentProcessID));
            more = Process32NextW(snapshot, &mut entry) != 0;
        }
        CloseHandle(snapshot);
    }
    out
}

pub(super) fn process_image(pid: u32) -> Option<std::path::PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return None;
        }
        let mut buffer = vec![0u16; 32_768];
        let mut size = buffer.len() as u32;
        let ok = QueryFullProcessImageNameW(handle, 0, buffer.as_mut_ptr(), &mut size) != 0;
        CloseHandle(handle);
        ok.then(|| std::ffi::OsString::from_wide(&buffer[..size as usize]).into())
    }
}

pub(super) fn pid_of_program(exe: &Path) -> Option<u32> {
    let want = exe.to_string_lossy().replace('/', "\\").to_lowercase();
    process_parents()
        .into_iter()
        .map(|(pid, _)| pid)
        .filter(|pid| *pid != 0)
        .find(|pid| {
            process_image(*pid).is_some_and(|image| image.to_string_lossy().to_lowercase() == want)
        })
}

pub(super) fn process_alive(pid: u32) -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, STILL_ACTIVE};
    use windows_sys::Win32::System::Threading::{
        GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return false;
        }
        let mut code = 0u32;
        let read = GetExitCodeProcess(handle, &mut code) != 0;
        CloseHandle(handle);
        read && code == STILL_ACTIVE as u32
    }
}

const GPU_PREFERENCES: &str = r"Software\Microsoft\DirectX\UserGpuPreferences";

pub(super) fn prefer_high_performance_gpu(exe: &Path) -> Result<bool, String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegCreateKeyExW, RegQueryValueExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER,
        KEY_QUERY_VALUE, KEY_SET_VALUE, REG_OPTION_NON_VOLATILE, REG_SZ,
    };
    let wide = |s: &std::ffi::OsStr| s.encode_wide().chain([0]).collect::<Vec<u16>>();
    let subkey = wide(std::ffi::OsStr::new(GPU_PREFERENCES));
    let name = wide(exe.as_os_str());
    let mut key: HKEY = std::ptr::null_mut();
    unsafe {
        let opened = RegCreateKeyExW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            0,
            std::ptr::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_QUERY_VALUE | KEY_SET_VALUE,
            std::ptr::null(),
            &mut key,
            std::ptr::null_mut(),
        );
        if opened != 0 {
            return Err(format!(
                "the graphics settings key could not be opened (error {opened})"
            ));
        }
        let mut kind = 0u32;
        let mut buffer = vec![0u16; 512];
        let mut bytes = (buffer.len() * 2) as u32;
        let read = RegQueryValueExW(
            key,
            name.as_ptr(),
            std::ptr::null(),
            &mut kind,
            buffer.as_mut_ptr().cast(),
            &mut bytes,
        );
        let existing = (read == 0 && kind == REG_SZ).then(|| {
            let units = &buffer[..(bytes as usize / 2).min(buffer.len())];
            let end = units.iter().position(|&u| u == 0).unwrap_or(units.len());
            String::from_utf16_lossy(&units[..end])
        });
        const ERROR_MORE_DATA: u32 = 234;
        let leave = (read == 0 && existing.is_none()) || read == ERROR_MORE_DATA;
        let written = match (!leave)
            .then(|| super::gpu_preference_with_high_performance(existing.as_deref()))
            .flatten()
        {
            None => Ok(false),
            Some(value) => {
                let data = wide(std::ffi::OsStr::new(&value));
                let set = RegSetValueExW(
                    key,
                    name.as_ptr(),
                    0,
                    REG_SZ,
                    data.as_ptr().cast(),
                    (data.len() * 2) as u32,
                );
                if set == 0 {
                    Ok(true)
                } else {
                    Err(format!(
                        "the graphics setting could not be written (error {set})"
                    ))
                }
            }
        };
        RegCloseKey(key);
        written
    }
}

#[cfg(test)]
mod tests {
    use super::command_line;

    #[test]
    fn an_idle_worker_is_lifted_and_a_normal_one_is_left_alone() {
        use std::os::windows::process::CommandExt;
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Threading::{
            GetPriorityClass, OpenProcess, BELOW_NORMAL_PRIORITY_CLASS, CREATE_NO_WINDOW,
            IDLE_PRIORITY_CLASS, NORMAL_PRIORITY_CLASS, PROCESS_QUERY_LIMITED_INFORMATION,
        };
        let start = |class: u32| {
            std::process::Command::new("ping")
                .args(["-n", "20", "127.0.0.1"])
                .stdout(std::process::Stdio::null())
                .creation_flags(CREATE_NO_WINDOW | class)
                .spawn()
                .unwrap()
        };
        let class = |pid: u32| unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            let class = GetPriorityClass(handle);
            CloseHandle(handle);
            class
        };
        let (mut idle, mut normal) = (start(IDLE_PRIORITY_CLASS), start(NORMAL_PRIORITY_CLASS));
        super::lift_idle_workers(std::process::id());
        let after = (class(idle.id()), class(normal.id()));
        let _ = (idle.kill(), normal.kill());
        let _ = (idle.wait(), normal.wait());
        assert_eq!(after, (BELOW_NORMAL_PRIORITY_CLASS, NORMAL_PRIORITY_CLASS));
    }

    #[test]
    fn an_unsigned_program_is_not_validly_signed() {
        let me = std::env::current_exe().unwrap();
        assert_eq!(super::file_signer(&me), Err("NotSigned".to_string()));
        assert!(super::file_signer(std::path::Path::new(r"C:\no\such\file.dll")).is_err());
        if let Some(sample) = std::env::var_os("DVR_SIGNED_SAMPLE") {
            for path in std::env::split_paths(&sample) {
                println!("{} -> {:?}", path.display(), super::file_signer(&path));
            }
        }
    }

    #[test]
    fn a_command_line_quotes_what_windows_would_split() {
        let args = |list: &[&str]| list.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(command_line(&args(&["--fast", "-x"])), "--fast -x");
        assert_eq!(
            command_line(&args(&[r"C:\Games\My Game\", "", r#"say "hi""#])),
            r#""C:\Games\My Game\\" "" "say \"hi\"""#
        );
        assert_eq!(command_line(&args(&[r"a\\b"])), r"a\\b");
    }

    #[test]
    fn programs_playing_sound_are_named_in_lowercase() {
        use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};
        let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
        let names = super::sounding();
        assert!(names
            .iter()
            .all(|n| !n.is_empty() && *n == n.to_ascii_lowercase()));
        assert_eq!(
            super::listed(&std::collections::HashSet::new()),
            "none right now"
        );
        let two = ["fl64".to_owned(), "brave".to_owned()]
            .into_iter()
            .collect();
        assert_eq!(super::listed(&two), "brave, fl64");
        if com {
            unsafe { CoUninitialize() };
        }
    }
}

#[cfg(test)]
mod build_tools_tests {
    use super::*;

    #[test]
    fn the_linker_without_the_c_runtime_libraries_is_not_enough() {
        let root = std::env::temp_dir().join(format!("vil-msvc-{}", std::process::id()));
        let version = root.join("14.44.35207");
        let bin = version.join("bin").join("Hostx64").join("x64");
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::write(bin.join("link.exe"), b"").unwrap();
        assert!(msvc_version_ready(&version, false));
        assert!(!msvc_version_ready(&version, true));
        let lib = version.join("lib").join("x64");
        std::fs::create_dir_all(&lib).unwrap();
        std::fs::write(lib.join("msvcrt.lib"), b"").unwrap();
        assert!(msvc_version_ready(&version, true));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn sdk_versions_sort_newest_first_by_number() {
        let mut versions = vec![
            "10.0.19041.0".to_string(),
            "10.0.26100.0".to_string(),
            "10.0.22621.0".to_string(),
            "10.0.22621.0".to_string(),
        ];
        newest_first(&mut versions);
        assert_eq!(versions, ["10.0.26100.0", "10.0.22621.0", "10.0.19041.0"]);
    }

    #[test]
    fn the_installer_adds_the_cpp_tools_and_the_sdk_of_that_version() {
        let args = modify_arguments(
            Path::new(r"C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools"),
            None,
        );
        assert!(args.starts_with(
            r#"modify --installPath "C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools""#
        ));
        assert!(args.contains("--add Microsoft.VisualStudio.Component.VC.Tools.x86.x64"));
        assert!(args.contains("Windows11SDK"));
        assert!(args.contains("--passive"));
        let old = modify_arguments(
            Path::new(r"C:\Program Files (x86)\Microsoft Visual Studio\2019\Community"),
            None,
        );
        assert!(old.contains("Windows10SDK"));
        let vs2026 = modify_arguments(
            Path::new(r"C:\Program Files\Microsoft Visual Studio\18\Community"),
            None,
        );
        assert!(vs2026.contains("Windows11SDK.26100"));
        let own = modify_arguments(Path::new(r"E:\c++studios"), Some(18));
        assert!(own.contains(r#"--installPath "E:\c++studios""#));
        assert!(own.contains("Windows11SDK.26100"));
        assert!(modify_arguments(Path::new(r"E:\c++studios"), Some(16)).contains("Windows10SDK"));
        assert!(modify_arguments(Path::new(r"E:\c++studios"), None).contains("Windows11SDK.22621"));
        assert_eq!(major_of("17.14.36310.24\r\n"), Some(17));
        assert_eq!(major_of(""), None);
    }

    #[test]
    fn the_sdk_folder_is_read_from_its_registry_entry() {
        let output = "\r\nHKEY_LOCAL_MACHINE\\SOFTWARE\\Microsoft\\Windows Kits\\Installed Roots\r\n    KitsRoot10    REG_SZ    D:\\Windows Kits\\10\\\r\n\r\n";
        assert_eq!(
            kits_root_from(output),
            Some(PathBuf::from(r"D:\Windows Kits\10\"))
        );
        assert_eq!(
            kits_root_from(
                "ERROR: The system was unable to find the specified registry key or value."
            ),
            None
        );
        assert_eq!(
            kits_root_from("    KitsRoot81    REG_SZ    C:\\Kits\\8.1\\"),
            None
        );
    }

    #[test]
    fn this_pc_s_build_tools_answer_with_their_missing_parts() {
        assert_eq!(build_tools_installed(), build_tools_missing().is_empty());
    }

    #[test]
    fn a_lib_path_without_kernel32_does_not_link() {
        let dir = std::env::temp_dir().join(format!("vil-lib-{}", std::process::id()));
        let um = dir.join("um");
        std::fs::create_dir_all(&um).unwrap();
        let lib = format!("{};{};", dir.join("ucrt").display(), um.display());
        assert!(!lib_has(&lib, "kernel32.lib"));
        std::fs::write(um.join("kernel32.lib"), b"").unwrap();
        assert!(lib_has(&lib, "kernel32.lib"));
        assert!(!lib_has("", "kernel32.lib"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod game_search_tests {
    use super::searchable_drive;

    #[test]
    fn only_local_drives_are_searched_for_the_game() {
        assert!(searchable_drive(3));
        assert!(searchable_drive(2));
        assert!(!searchable_drive(4));
        assert!(!searchable_drive(5));
        assert!(!searchable_drive(1));
        assert!(!searchable_drive(0));
    }
}

pub(super) fn registry_string(machine: bool, key: &str, value: Option<&str>) -> Option<String> {
    use windows_sys::Win32::System::Registry::{
        RegGetValueW, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_EXPAND_SZ, RRF_RT_REG_SZ,
    };
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let hive = if machine {
        HKEY_LOCAL_MACHINE
    } else {
        HKEY_CURRENT_USER
    };
    let subkey = wide(key);
    let name = value.map(wide);
    let name_ptr = name.as_ref().map_or(std::ptr::null(), |n| n.as_ptr());
    let mut buffer = vec![0u16; 1024];
    let mut bytes = (buffer.len() * 2) as u32;
    let read = unsafe {
        RegGetValueW(
            hive,
            subkey.as_ptr(),
            name_ptr,
            RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ,
            std::ptr::null_mut(),
            buffer.as_mut_ptr().cast(),
            &mut bytes,
        )
    };
    if read != 0 {
        return None;
    }
    let units = &buffer[..(bytes as usize / 2).min(buffer.len())];
    let end = units.iter().position(|&u| u == 0).unwrap_or(units.len());
    Some(String::from_utf16_lossy(&units[..end]))
}

pub(super) fn registry_dword(machine: bool, key: &str, value: &str) -> Option<u32> {
    use windows_sys::Win32::System::Registry::{
        RegGetValueW, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD,
    };
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let hive = if machine {
        HKEY_LOCAL_MACHINE
    } else {
        HKEY_CURRENT_USER
    };
    let (subkey, name) = (wide(key), wide(value));
    let mut data = 0u32;
    let mut bytes = std::mem::size_of::<u32>() as u32;
    let read = unsafe {
        RegGetValueW(
            hive,
            subkey.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            (&mut data as *mut u32).cast(),
            &mut bytes,
        )
    };
    (read == 0).then_some(data)
}

pub(super) fn zone_identifier(path: &Path) -> Option<Vec<u8>> {
    let mut stream = path.as_os_str().to_os_string();
    stream.push(":Zone.Identifier");
    std::fs::read(stream).ok()
}

pub(super) struct DiscordPipe {
    file: std::fs::File,
    wait: std::time::Duration,
}

pub(super) fn discord_pipe(index: u8, wait: std::time::Duration) -> Option<DiscordPipe> {
    std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(format!(r"\\.\pipe\discord-ipc-{index}"))
        .ok()
        .map(|file| DiscordPipe { file, wait })
}

impl std::io::Read for DiscordPipe {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::System::Pipes::PeekNamedPipe;
        let until = std::time::Instant::now() + self.wait;
        loop {
            let mut ready = 0u32;
            let ok = unsafe {
                PeekNamedPipe(
                    self.file.as_raw_handle(),
                    std::ptr::null_mut(),
                    0,
                    std::ptr::null_mut(),
                    &mut ready,
                    std::ptr::null_mut(),
                )
            };
            if ok == 0 {
                return Err(std::io::Error::last_os_error());
            }
            if ready > 0 {
                return std::io::Read::read(&mut self.file, buf);
            }
            if std::time::Instant::now() >= until {
                return Err(std::io::ErrorKind::TimedOut.into());
            }
            std::thread::sleep(std::time::Duration::from_millis(15));
        }
    }
}

impl std::io::Write for DiscordPipe {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        std::io::Write::write(&mut self.file, buf)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        std::io::Write::flush(&mut self.file)
    }
}
