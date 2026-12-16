pub(crate) const FLAG: &str = "--nv-shader-heap";
pub(crate) const SIZE_FLAG: &str = "--mb";
pub(crate) const SIZES_MB: [u32; 2] = [1024, 2048];
pub(crate) const SETTING: u32 = 0x001A_BC0F;
pub(crate) const CACHE_FLAG: &str = "--cache-unlimited";
pub(crate) const CACHE_SETTING: u32 = 0x00AC_8497;
pub(crate) const CACHE_UNLIMITED: u32 = 0xFFFF_FFFF;
pub(crate) const HEAP_BIT: u32 = 0x4000_0000;
pub(crate) const PROFILE: &str = "larp";
pub(crate) const SIZED_PROFILE: &str = "Larp (shader heap)";
pub(crate) const MOST_NAMES: usize = 8;
pub(crate) const INVALID_USER_PRIVILEGE: i32 = -137;

#[cfg(target_pointer_width = "64")]
pub(crate) const DLL: &str = "nvapi64.dll";
#[cfg(not(target_pointer_width = "64"))]
pub(crate) const DLL: &str = "nvapi.dll";

const SET: i32 = 0;
const ALREADY_ON: i32 = 10;
const REFUSED: i32 = 11;
const NOT_NVIDIA: i32 = 12;
const NVAPI_ERROR: i32 = 1000;

const NVAPI_LIBRARY_NOT_FOUND: i32 = -2;
const NVAPI_NVIDIA_DEVICE_NOT_FOUND: i32 = -6;

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    Set,
    AlreadyOn,
    Refused,
    NotNvidia,
    Nvapi(i32),
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Want {
    Bit,
    Size(u32),
    Cache,
}

impl Want {
    pub(crate) fn setting(self) -> u32 {
        match self {
            Want::Bit | Want::Size(_) => SETTING,
            Want::Cache => CACHE_SETTING,
        }
    }

    #[cfg(any(windows, test))]
    fn profile(self) -> &'static str {
        match self {
            Want::Bit | Want::Cache => PROFILE,
            Want::Size(_) => SIZED_PROFILE,
        }
    }

    #[cfg(any(windows, test))]
    fn value(self, current: Option<u32>) -> (u32, bool) {
        match self {
            Want::Bit => with_heap_bit(current),
            Want::Size(mb) => {
                let bytes = mb.saturating_mul(1 << 20);
                match current {
                    Some(now) if now >= bytes => (now, false),
                    _ => (bytes, true),
                }
            }
            Want::Cache => (CACHE_UNLIMITED, current != Some(CACHE_UNLIMITED)),
        }
    }
}

pub(crate) fn command_args(want: Want, names: &[String]) -> Vec<String> {
    let mut args = vec![FLAG.to_owned()];
    match want {
        Want::Size(mb) => args.extend([SIZE_FLAG.to_owned(), mb.to_string()]),
        Want::Cache => args.push(CACHE_FLAG.to_owned()),
        Want::Bit => {}
    }
    args.extend(names.iter().cloned());
    args
}

pub(crate) fn run_if_asked(args: &[String]) -> Option<i32> {
    if args.get(1).map(String::as_str) != Some(FLAG) {
        return None;
    }
    Some(match asked(&args[2..]) {
        Ok((want, names)) => exit_code(turn_on(&names, want)),
        Err(_) => REFUSED,
    })
}

pub(crate) fn asked(args: &[String]) -> Result<(Want, Vec<String>), String> {
    let (want, names) = match args {
        [flag, mb, names @ ..] if flag == SIZE_FLAG => (Want::Size(size(mb)?), names),
        [flag, names @ ..] if flag == CACHE_FLAG => (Want::Cache, names),
        names => (Want::Bit, names),
    };
    Ok((want, checked_names(names)?))
}

fn size(mb: &str) -> Result<u32, String> {
    mb.parse::<u32>()
        .ok()
        .filter(|mb| SIZES_MB.contains(mb))
        .ok_or_else(|| format!("{mb:?} MB is not a shader heap size DVR sets"))
}

pub(crate) fn needs_administrator(outcome: &Outcome) -> bool {
    *outcome == Outcome::Nvapi(INVALID_USER_PRIVILEGE)
}

pub(crate) fn checked_names(names: &[String]) -> Result<Vec<String>, String> {
    if names.is_empty() {
        return Err("no program names were given".into());
    }
    if names.len() > MOST_NAMES {
        return Err(format!(
            "at most {MOST_NAMES} program names are taken at once"
        ));
    }
    match names.iter().find(|name| !plain_program_name(name)) {
        Some(name) => Err(format!("{name:?} is not a plain program file name")),
        None => Ok(names.to_vec()),
    }
}

fn plain_program_name(name: &str) -> bool {
    let length = name.chars().count();
    (5..=255).contains(&length)
        && name.to_ascii_lowercase().ends_with(".exe")
        && !name.starts_with([' ', '.'])
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, ' ' | '.' | '-' | '_' | '(' | ')'))
}

#[cfg(any(windows, test))]
pub(crate) fn with_heap_bit(current: Option<u32>) -> (u32, bool) {
    let wanted = current.unwrap_or(0) | HEAP_BIT;
    (wanted, current != Some(wanted))
}

fn exit_code(result: Result<bool, i32>) -> i32 {
    match result {
        Ok(true) => SET,
        Ok(false) => ALREADY_ON,
        Err(NVAPI_LIBRARY_NOT_FOUND | NVAPI_NVIDIA_DEVICE_NOT_FOUND) => NOT_NVIDIA,
        Err(status) => NVAPI_ERROR.saturating_add(status.saturating_abs()),
    }
}

pub(crate) fn outcome(code: Option<i32>) -> Outcome {
    match code {
        Some(SET) => Outcome::Set,
        Some(ALREADY_ON) => Outcome::AlreadyOn,
        Some(REFUSED) => Outcome::Refused,
        Some(NOT_NVIDIA) => Outcome::NotNvidia,
        Some(code) if code > NVAPI_ERROR && code < NVAPI_ERROR * 2 => {
            Outcome::Nvapi(NVAPI_ERROR - code)
        }
        _ => Outcome::Failed,
    }
}

pub(crate) fn driver_present() -> bool {
    if !cfg!(windows) {
        return false;
    }
    std::env::var_os("SystemRoot")
        .or_else(|| std::env::var_os("windir"))
        .map(std::path::PathBuf::from)
        .is_some_and(|root| root.join("System32").join(DLL).is_file())
}

#[cfg(windows)]
fn turn_on(names: &[String], want: Want) -> Result<bool, i32> {
    match drs::Api::load() {
        Some(api) => unsafe { api.turn_on(names, want) },
        None => Err(NVAPI_LIBRARY_NOT_FOUND),
    }
}

#[cfg(not(windows))]
fn turn_on(_names: &[String], _want: Want) -> Result<bool, i32> {
    Err(NVAPI_LIBRARY_NOT_FOUND)
}

#[cfg(windows)]
mod drs {
    use super::Want;
    use std::ffi::c_void;
    use windows_sys::Win32::Foundation::{FreeLibrary, HMODULE};
    use windows_sys::Win32::System::LibraryLoader::{
        GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32,
    };

    const UNICODE: usize = 2048;
    const BINARY: usize = 1025;

    const OK: i32 = 0;
    const NO_FUNCTION: i32 = -3;
    const SETTING_NOT_FOUND: i32 = -160;
    const PROFILE_NOT_FOUND: i32 = -163;
    const EXECUTABLE_NOT_FOUND: i32 = -166;
    const DATATYPE_MISMATCH: i32 = -168;
    const DWORD_TYPE: u32 = 0;

    const INITIALIZE: u32 = 0x0150_E828;
    const UNLOAD: u32 = 0xD22B_DD7E;
    const CREATE_SESSION: u32 = 0x0694_D52E;
    const DESTROY_SESSION: u32 = 0xDAD9_CFF8;
    const LOAD_SETTINGS: u32 = 0x375D_BD6B;
    const SAVE_SETTINGS: u32 = 0xFCBC_7E14;
    const CREATE_PROFILE: u32 = 0xCC17_6068;
    const FIND_PROFILE: u32 = 0x7E4A_9A0B;
    const CREATE_APPLICATION: u32 = 0x4347_A9DE;
    const FIND_APPLICATION: u32 = 0xEEE5_66B2;
    const SET_SETTING: u32 = 0x577D_D202;
    const GET_SETTING: u32 = 0x73BF_8338;

    type Handle = *mut c_void;
    type QueryInterface = unsafe extern "C" fn(u32) -> *mut c_void;
    type Plain = unsafe extern "C" fn() -> i32;
    type CreateSession = unsafe extern "C" fn(*mut Handle) -> i32;
    type OnSession = unsafe extern "C" fn(Handle) -> i32;
    type FindApplication =
        unsafe extern "C" fn(Handle, *const u16, *mut Handle, *mut Application) -> i32;
    type FindProfile = unsafe extern "C" fn(Handle, *const u16, *mut Handle) -> i32;
    type CreateProfile = unsafe extern "C" fn(Handle, *mut Profile, *mut Handle) -> i32;
    type CreateApplication = unsafe extern "C" fn(Handle, Handle, *mut Application) -> i32;
    type GetSetting = unsafe extern "C" fn(Handle, Handle, u32, *mut Setting) -> i32;
    type SetSetting = unsafe extern "C" fn(Handle, Handle, *mut Setting) -> i32;

    #[repr(C)]
    struct Setting {
        version: u32,
        name: [u16; UNICODE],
        id: u32,
        kind: u32,
        location: u32,
        current_predefined: u32,
        predefined_valid: u32,
        predefined: [u32; BINARY],
        current: [u32; BINARY],
    }

    #[repr(C)]
    struct Application {
        version: u32,
        predefined: u32,
        name: [u16; UNICODE],
        friendly_name: [u16; UNICODE],
        launcher: [u16; UNICODE],
        file_in_folder: [u16; UNICODE],
        flags: u32,
        command_line: [u16; UNICODE],
    }

    #[repr(C)]
    struct Profile {
        version: u32,
        name: [u16; UNICODE],
        gpu_support: u32,
        predefined: u32,
        apps: u32,
        settings: u32,
    }

    const _: () = assert!(std::mem::size_of::<Setting>() == 12320);
    const _: () = assert!(std::mem::size_of::<Application>() == 20492);
    const _: () = assert!(std::mem::size_of::<Profile>() == 4116);

    const fn version(size: usize, number: u32) -> u32 {
        size as u32 | (number << 16)
    }

    const SETTING_VERSION: u32 = version(std::mem::size_of::<Setting>(), 1);
    const APPLICATION_VERSION: u32 = version(std::mem::size_of::<Application>(), 4);
    const PROFILE_VERSION: u32 = version(std::mem::size_of::<Profile>(), 1);

    fn wide(text: &str) -> Box<[u16; UNICODE]> {
        let mut out = Box::new([0u16; UNICODE]);
        for (slot, unit) in out.iter_mut().zip(text.encode_utf16().take(UNICODE - 1)) {
            *slot = unit;
        }
        out
    }

    fn zeroed<T>() -> Box<T> {
        unsafe { Box::new(std::mem::zeroed()) }
    }

    fn check(status: i32) -> Result<(), i32> {
        if status == OK {
            Ok(())
        } else {
            Err(status)
        }
    }

    pub(super) struct Api {
        module: HMODULE,
        query: QueryInterface,
    }

    impl Drop for Api {
        fn drop(&mut self) {
            unsafe {
                FreeLibrary(self.module);
            }
        }
    }

    impl Api {
        pub(super) fn load() -> Option<Api> {
            let name: Vec<u16> = super::DLL.encode_utf16().chain([0]).collect();
            let module = unsafe {
                LoadLibraryExW(
                    name.as_ptr(),
                    std::ptr::null_mut(),
                    LOAD_LIBRARY_SEARCH_SYSTEM32,
                )
            };
            if module.is_null() {
                return None;
            }
            let found = unsafe { GetProcAddress(module, c"nvapi_QueryInterface".as_ptr().cast()) };
            let Some(found) = found else {
                unsafe {
                    FreeLibrary(module);
                }
                return None;
            };
            let query = unsafe {
                std::mem::transmute::<unsafe extern "system" fn() -> isize, QueryInterface>(found)
            };
            Some(Api { module, query })
        }

        unsafe fn function<T: Copy>(&self, id: u32) -> Result<T, i32> {
            assert_eq!(std::mem::size_of::<T>(), std::mem::size_of::<*mut c_void>());
            let address = (self.query)(id);
            if address.is_null() {
                return Err(NO_FUNCTION);
            }
            Ok(std::mem::transmute_copy::<*mut c_void, T>(&address))
        }

        pub(super) unsafe fn turn_on(&self, names: &[String], want: Want) -> Result<bool, i32> {
            let initialize: Plain = self.function(INITIALIZE)?;
            check(initialize())?;
            let result = self.in_session(names, want);
            if let Ok(unload) = self.function::<Plain>(UNLOAD) {
                unload();
            }
            result
        }

        unsafe fn in_session(&self, names: &[String], want: Want) -> Result<bool, i32> {
            let create: CreateSession = self.function(CREATE_SESSION)?;
            let destroy: OnSession = self.function(DESTROY_SESSION)?;
            let mut session: Handle = std::ptr::null_mut();
            check(create(&mut session))?;
            let result = self.change(session, names, want);
            destroy(session);
            result
        }

        unsafe fn change(
            &self,
            session: Handle,
            names: &[String],
            want: Want,
        ) -> Result<bool, i32> {
            let load: OnSession = self.function(LOAD_SETTINGS)?;
            let save: OnSession = self.function(SAVE_SETTINGS)?;
            check(load(session))?;
            let mut changed = false;
            for name in names {
                let (profile, added) = self.profile_for(session, name, want.profile())?;
                changed |= added;
                changed |= self.heap_on(session, profile, want)?;
            }
            if changed {
                check(save(session))?;
            }
            Ok(changed)
        }

        unsafe fn profile_for(
            &self,
            session: Handle,
            name: &str,
            own: &str,
        ) -> Result<(Handle, bool), i32> {
            let find: FindApplication = self.function(FIND_APPLICATION)?;
            let mut profile: Handle = std::ptr::null_mut();
            let mut application = zeroed::<Application>();
            application.version = APPLICATION_VERSION;
            let program = wide(name);
            match find(session, program.as_ptr(), &mut profile, &mut *application) {
                OK => return Ok((profile, false)),
                EXECUTABLE_NOT_FOUND => {}
                status => return Err(status),
            }
            let profile = self.own_profile(session, own)?;
            let create: CreateApplication = self.function(CREATE_APPLICATION)?;
            let mut application = zeroed::<Application>();
            application.version = APPLICATION_VERSION;
            application.name = *program;
            application.friendly_name = *program;
            check(create(session, profile, &mut *application))?;
            Ok((profile, true))
        }

        unsafe fn own_profile(&self, session: Handle, own: &str) -> Result<Handle, i32> {
            let find: FindProfile = self.function(FIND_PROFILE)?;
            let name = wide(own);
            let mut profile: Handle = std::ptr::null_mut();
            match find(session, name.as_ptr(), &mut profile) {
                OK => return Ok(profile),
                PROFILE_NOT_FOUND => {}
                status => return Err(status),
            }
            let create: CreateProfile = self.function(CREATE_PROFILE)?;
            let mut info = zeroed::<Profile>();
            info.version = PROFILE_VERSION;
            info.name = *name;
            check(create(session, &mut *info, &mut profile))?;
            Ok(profile)
        }

        unsafe fn heap_on(
            &self,
            session: Handle,
            profile: Handle,
            want: Want,
        ) -> Result<bool, i32> {
            let get: GetSetting = self.function(GET_SETTING)?;
            let set: SetSetting = self.function(SET_SETTING)?;
            let mut now = zeroed::<Setting>();
            now.version = SETTING_VERSION;
            let current = match get(session, profile, want.setting(), &mut *now) {
                OK if now.kind == DWORD_TYPE => Some(now.current[0]),
                OK => return Err(DATATYPE_MISMATCH),
                SETTING_NOT_FOUND => None,
                status => return Err(status),
            };
            let (value, changes) = want.value(current);
            if !changes {
                return Ok(false);
            }
            let mut wanted = zeroed::<Setting>();
            wanted.version = SETTING_VERSION;
            wanted.id = want.setting();
            wanted.kind = DWORD_TYPE;
            wanted.current[0] = value;
            check(set(session, profile, &mut *wanted))?;
            Ok(true)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|name| (*name).to_owned()).collect()
    }

    #[test]
    fn only_plain_program_names_reach_the_driver() {
        assert!(checked_names(&names(&["vodka.exe", "vodka-ar-core.exe"])).is_ok());
        assert!(checked_names(&names(&["Larp City (1).EXE", "larp_2.exe"])).is_ok());
        for bad in [
            "",
            ".exe",
            "vodka",
            "vodka.dll",
            "C:\\Games\\vodka.exe",
            "..\\vodka.exe",
            "games/vodka.exe",
            "vodka.exe\" --x",
            "vodka;calc.exe",
            "vodka&.exe",
            " vodka.exe",
            ".vodka.exe",
            "vodka.exe:stream",
            "vodka*.exe",
        ] {
            assert!(checked_names(&names(&[bad])).is_err(), "{bad:?}");
        }
        assert!(checked_names(&[]).is_err());
        let eight: Vec<String> = (0..8).map(|n| format!("port{n}.exe")).collect();
        assert!(checked_names(&eight).is_ok());
        let nine: Vec<String> = (0..9).map(|n| format!("port{n}.exe")).collect();
        assert!(checked_names(&nine).is_err());
        assert!(checked_names(&names(&["vodka.exe", "C:\\x.exe"])).is_err());
    }

    #[test]
    fn the_heap_bit_is_added_to_what_the_driver_has() {
        assert_eq!(with_heap_bit(None), (0x4000_0000, true));
        assert_eq!(with_heap_bit(Some(0)), (0x4000_0000, true));
        assert_eq!(with_heap_bit(Some(0x0000_0105)), (0x4000_0105, true));
        assert_eq!(with_heap_bit(Some(0x4000_0000)), (0x4000_0000, false));
        assert_eq!(with_heap_bit(Some(0xC000_0001)), (0xC000_0001, false));
        assert_eq!(SETTING, 0x001A_BC0F);
    }

    #[test]
    fn the_helpers_exit_code_tells_the_launcher_what_happened() {
        assert_eq!(outcome(Some(exit_code(Ok(true)))), Outcome::Set);
        assert_eq!(outcome(Some(exit_code(Ok(false)))), Outcome::AlreadyOn);
        assert_eq!(outcome(Some(exit_code(Err(-2)))), Outcome::NotNvidia);
        assert_eq!(outcome(Some(exit_code(Err(-6)))), Outcome::NotNvidia);
        assert_eq!(outcome(Some(exit_code(Err(-137)))), Outcome::Nvapi(-137));
        assert_eq!(outcome(Some(exit_code(Err(-182)))), Outcome::Nvapi(-182));
        assert_eq!(outcome(Some(REFUSED)), Outcome::Refused);
        assert_eq!(outcome(Some(101)), Outcome::Failed);
        assert_eq!(outcome(Some(1)), Outcome::Failed);
        assert_eq!(outcome(None), Outcome::Failed);
        assert!(needs_administrator(&outcome(Some(exit_code(Err(-137))))));
        assert!(!needs_administrator(&outcome(Some(exit_code(Err(-182))))));
        assert!(!needs_administrator(&outcome(Some(exit_code(Ok(false))))));
        assert!(!needs_administrator(&outcome(Some(exit_code(Err(-6))))));
    }

    #[test]
    fn the_helper_takes_a_size_only_from_the_sizes_dvr_sets() {
        let both = names(&["vodka.exe", "vodka-ar-core.exe"]);
        assert_eq!(asked(&both), Ok((Want::Bit, both.clone())));
        assert_eq!(
            asked(&names(&["--mb", "2048", "larp.exe"])),
            Ok((Want::Size(2048), names(&["larp.exe"])))
        );
        assert_eq!(
            asked(&names(&["--mb", "1024", "larp.exe", "larp-ar-core.exe"])),
            Ok((Want::Size(1024), names(&["larp.exe", "larp-ar-core.exe"])))
        );
        for bad in [
            &["--mb", "4096", "larp.exe"][..],
            &["--mb", "512", "larp.exe"],
            &["--mb", "x", "larp.exe"],
            &["--mb", "-1", "larp.exe"],
            &["--mb", "2048"],
            &["--mb"],
            &["larp.exe", "--mb", "2048"],
            &["--mb", "2048", "C:\\Games\\larp.exe"],
        ] {
            assert!(asked(&names(bad)).is_err(), "{bad:?}");
        }
        assert_eq!(
            asked(&names(&["--cache-unlimited", "vodka.exe"])),
            Ok((Want::Cache, names(&["vodka.exe"])))
        );
        assert!(asked(&names(&["--cache-unlimited"])).is_err());
        assert!(asked(&names(&["--cache-unlimited", "C:\\x\\vodka.exe"])).is_err());
        for want in [Want::Bit, Want::Size(1024), Want::Size(2048), Want::Cache] {
            let line = command_args(want, &both);
            assert_eq!(line[0], FLAG);
            assert_eq!(asked(&line[1..]), Ok((want, both.clone())));
        }
        assert_eq!(command_args(Want::Bit, &both)[1..], both[..]);
    }

    #[test]
    fn a_sized_heap_is_raised_to_its_size_and_never_lowered() {
        assert_eq!(Want::Size(1024).value(None), (0x4000_0000, true));
        assert_eq!(Want::Size(2048).value(None), (0x8000_0000, true));
        assert_eq!(
            Want::Size(2048).value(Some(0x2000_0000)),
            (0x8000_0000, true)
        );
        assert_eq!(
            Want::Size(1024).value(Some(0x4000_0000)),
            (0x4000_0000, false)
        );
        assert_eq!(
            Want::Size(1024).value(Some(0x8000_0000)),
            (0x8000_0000, false)
        );
        assert_eq!(
            Want::Size(2048).value(Some(0xFF00_0000)),
            (0xFF00_0000, false)
        );
        assert_eq!(Want::Bit.value(Some(0x8000_0000)), (0xC000_0000, true));
        assert_eq!(Want::Bit.value(Some(0x4000_0000)), (0x4000_0000, false));
        assert_eq!(Want::Bit.profile(), PROFILE);
        assert_eq!(Want::Size(2048).profile(), "Larp (shader heap)");
    }

    #[test]
    fn the_shader_cache_is_set_to_unlimited_in_the_ports_own_profile() {
        assert_eq!(CACHE_SETTING, 0x00AC_8497);
        assert_eq!(Want::Cache.setting(), CACHE_SETTING);
        assert_eq!(Want::Bit.setting(), SETTING);
        assert_eq!(Want::Size(1024).setting(), SETTING);
        assert_eq!(Want::Cache.profile(), PROFILE);
        assert_eq!(Want::Cache.value(None), (0xFFFF_FFFF, true));
        assert_eq!(Want::Cache.value(Some(0x4000)), (0xFFFF_FFFF, true));
        assert_eq!(Want::Cache.value(Some(0xFFFF_FFFF)), (0xFFFF_FFFF, false));
    }

    #[test]
    fn the_helper_runs_only_when_asked_and_refuses_paths() {
        let args = |list: &[&str]| -> Vec<String> { names(list) };
        assert_eq!(run_if_asked(&args(&["dvr.exe"])), None);
        assert_eq!(run_if_asked(&args(&["dvr.exe", "--json", FLAG])), None);
        assert_eq!(run_if_asked(&args(&["dvr.exe", FLAG])), Some(REFUSED));
        assert_eq!(
            run_if_asked(&args(&["dvr.exe", FLAG, "C:\\Windows\\x.exe"])),
            Some(REFUSED)
        );
    }
}
