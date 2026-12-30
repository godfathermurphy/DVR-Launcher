use serde::Serialize;
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const XBOX_TOKENS: &str = "XblGrts|";
const OLD: u64 = 90 * 24 * 60 * 60;
const FRESH: Duration = Duration::from_secs(30);

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub(crate) struct Vault {
    pub refused: Option<u32>,
    pub old: usize,
    pub bytes: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub(crate) struct Freed {
    pub removed: usize,
    pub kept: usize,
    pub vault: Vault,
}

struct Entry {
    name: Vec<u16>,
    written: u64,
    bytes: u64,
}

trait Store {
    fn try_saving(&self) -> Result<(), u32>;
    fn entries(&self) -> Result<Vec<Entry>, u32>;
    fn remove(&self, name: &[u16]) -> Result<(), u32>;
}

fn is_old_token(entry: &Entry, now: u64) -> bool {
    let prefix: Vec<u16> = XBOX_TOKENS.encode_utf16().collect();
    entry.name.starts_with(&prefix) && entry.written > 0 && now.saturating_sub(entry.written) > OLD
}

fn old_tokens(store: &dyn Store, now: u64) -> Vec<Entry> {
    let mut entries = store.entries().unwrap_or_default();
    entries.retain(|entry| is_old_token(entry, now));
    entries
}

fn look(store: &dyn Store, now: u64) -> Vault {
    let old = old_tokens(store, now);
    Vault {
        refused: store.try_saving().err(),
        old: old.len(),
        bytes: old.iter().map(|entry| entry.bytes).sum(),
    }
}

fn free(store: &dyn Store, now: u64) -> Freed {
    let mut removed = 0;
    let mut kept = 0;
    if store.try_saving().is_err() {
        for entry in old_tokens(store, now) {
            match store.remove(&entry.name) {
                Ok(()) => removed += 1,
                Err(_) => kept += 1,
            }
        }
    }
    Freed {
        removed,
        kept,
        vault: look(store, now),
    }
}

static WORKING: Mutex<()> = Mutex::new(());
static LAST: Mutex<Option<(Instant, Vault)>> = Mutex::new(None);

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub(crate) fn seen() -> Option<Vault> {
    if cfg!(test) || !cfg!(windows) {
        return None;
    }
    let last = *LAST.lock().unwrap();
    if let Some((at, vault)) = last {
        if at.elapsed() < FRESH {
            return Some(vault);
        }
    }
    let Ok(_working) = WORKING.try_lock() else {
        return last.map(|(_, vault)| vault);
    };
    let vault = look(&here::Here, now());
    *LAST.lock().unwrap() = Some((Instant::now(), vault));
    Some(vault)
}

pub(crate) fn free_old_tokens() -> Result<Freed, String> {
    if cfg!(test) || !cfg!(windows) {
        return Err(msg_str!("Vice Mods VI runs on Windows only.").into());
    }
    let _working = WORKING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let freed = free(&here::Here, now());
    *LAST.lock().unwrap() = Some((Instant::now(), freed.vault));
    Ok(freed)
}

pub(crate) fn open_manager() -> Result<(), String> {
    if !cfg!(windows) {
        return Err(msg_str!("Vice Mods VI runs on Windows only.").into());
    }
    let program = crate::dvr_runtimes::system32().join("control.exe");
    std::process::Command::new(&program)
        .args(["/name", "Microsoft.CredentialManager"])
        .spawn()
        .map(|_| ())
        .map_err(|error| {
            let program = program.display();
            msg!("Could not start {program}: {error}")
        })
}

#[cfg(windows)]
mod here {
    use super::{Entry, Store, XBOX_TOKENS};
    use windows_sys::Win32::Foundation::{GetLastError, ERROR_NOT_FOUND, FILETIME};
    use windows_sys::Win32::Security::Credentials::{
        CredDeleteW, CredEnumerateW, CredFree, CredWriteW, CREDENTIALW,
        CRED_MAX_CREDENTIAL_BLOB_SIZE, CRED_PERSIST_ENTERPRISE, CRED_TYPE_GENERIC,
    };

    const CHECK: &str = "DVR Launcher vault check";
    const TO_UNIX: u64 = 11_644_473_600;

    pub(super) struct Here;

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain([0]).collect()
    }

    fn done(ok: i32) -> Result<(), u32> {
        if ok != 0 {
            Ok(())
        } else {
            Err(unsafe { GetLastError() })
        }
    }

    fn unix(time: FILETIME) -> u64 {
        let ticks = (u64::from(time.dwHighDateTime) << 32) | u64::from(time.dwLowDateTime);
        (ticks / 10_000_000).saturating_sub(TO_UNIX)
    }

    impl Store for Here {
        fn try_saving(&self) -> Result<(), u32> {
            let mut name = wide(CHECK);
            let mut user = wide(CHECK);
            let mut blob = [0u8; CRED_MAX_CREDENTIAL_BLOB_SIZE as usize];
            unsafe {
                CredDeleteW(name.as_ptr(), CRED_TYPE_GENERIC, 0);
                let mut entry: CREDENTIALW = std::mem::zeroed();
                entry.Type = CRED_TYPE_GENERIC;
                entry.TargetName = name.as_mut_ptr();
                entry.UserName = user.as_mut_ptr();
                entry.CredentialBlobSize = blob.len() as u32;
                entry.CredentialBlob = blob.as_mut_ptr();
                entry.Persist = CRED_PERSIST_ENTERPRISE;
                done(CredWriteW(&entry, 0))?;
                CredDeleteW(name.as_ptr(), CRED_TYPE_GENERIC, 0);
            }
            Ok(())
        }

        fn entries(&self) -> Result<Vec<Entry>, u32> {
            let filter = wide(&format!("{XBOX_TOKENS}*"));
            let mut count = 0u32;
            let mut list: *mut *mut CREDENTIALW = std::ptr::null_mut();
            let listed = done(unsafe { CredEnumerateW(filter.as_ptr(), 0, &mut count, &mut list) });
            match listed {
                Err(ERROR_NOT_FOUND) => return Ok(Vec::new()),
                listed => listed?,
            }
            let mut entries = Vec::new();
            for at in 0..count as usize {
                let entry = unsafe { &**list.add(at) };
                if entry.Type != CRED_TYPE_GENERIC || entry.TargetName.is_null() {
                    continue;
                }
                let mut length = 0;
                while unsafe { *entry.TargetName.add(length) } != 0 {
                    length += 1;
                }
                entries.push(Entry {
                    name: unsafe { std::slice::from_raw_parts(entry.TargetName, length) }.to_vec(),
                    written: unix(entry.LastWritten),
                    bytes: u64::from(entry.CredentialBlobSize),
                });
            }
            unsafe { CredFree(list.cast()) };
            Ok(entries)
        }

        fn remove(&self, name: &[u16]) -> Result<(), u32> {
            let name: Vec<u16> = name.iter().copied().chain([0]).collect();
            done(unsafe { CredDeleteW(name.as_ptr(), CRED_TYPE_GENERIC, 0) })
        }
    }
}

#[cfg(not(windows))]
mod here {
    use super::{Entry, Store};

    pub(super) struct Here;

    impl Store for Here {
        fn try_saving(&self) -> Result<(), u32> {
            Ok(())
        }

        fn entries(&self) -> Result<Vec<Entry>, u32> {
            Ok(Vec::new())
        }

        fn remove(&self, _name: &[u16]) -> Result<(), u32> {
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    const NOW: u64 = 1_800_000_000;
    const DAY: u64 = 24 * 60 * 60;
    const FULL: u32 = 8;

    struct Fake {
        entries: RefCell<Vec<(String, u64, u64)>>,
        room: u64,
        locked: &'static str,
    }

    impl Fake {
        fn new(room: u64, entries: &[(&str, u64, u64)]) -> Self {
            Self {
                entries: RefCell::new(
                    entries
                        .iter()
                        .map(|(name, age, bytes)| ((*name).to_owned(), NOW - age * DAY, *bytes))
                        .collect(),
                ),
                room,
                locked: "none",
            }
        }

        fn names(&self) -> Vec<String> {
            self.entries.borrow().iter().map(|e| e.0.clone()).collect()
        }
    }

    impl Store for Fake {
        fn try_saving(&self) -> Result<(), u32> {
            let used: u64 = self.entries.borrow().iter().map(|e| e.2).sum();
            if used + 100 > self.room {
                Err(FULL)
            } else {
                Ok(())
            }
        }

        fn entries(&self) -> Result<Vec<Entry>, u32> {
            Ok(self
                .entries
                .borrow()
                .iter()
                .map(|(name, written, bytes)| Entry {
                    name: name.encode_utf16().collect(),
                    written: *written,
                    bytes: *bytes,
                })
                .collect())
        }

        fn remove(&self, name: &[u16]) -> Result<(), u32> {
            let name = String::from_utf16(name).unwrap();
            if name.contains(self.locked) {
                return Err(5);
            }
            self.entries.borrow_mut().retain(|e| e.0 != name);
            Ok(())
        }
    }

    const MIXED: &[(&str, u64, u64)] = &[
        ("XblGrts|a", 400, 300),
        ("XblGrts|b", 91, 200),
        ("XblGrts|new", 89, 150),
        ("Xbl|a", 400, 50),
        ("xblgrts|a", 400, 50),
        ("mail XblGrts|a", 900, 50),
        ("XblGrts", 900, 50),
        ("git", 900, 50),
    ];

    #[test]
    fn only_xbox_tokens_untouched_for_ninety_days_are_old() {
        let entry = |name: &str, written: u64| Entry {
            name: name.encode_utf16().collect(),
            written,
            bytes: 1,
        };
        assert!(is_old_token(&entry("XblGrts|x", NOW - 91 * DAY), NOW));
        assert!(!is_old_token(&entry("XblGrts|x", NOW - 90 * DAY), NOW));
        assert!(!is_old_token(&entry("XblGrts|x", NOW + DAY), NOW));
        assert!(!is_old_token(&entry("XblGrts|x", 0), NOW));
        for other in ["XblGrts", "Xbl|x", "xblgrts|x", " XblGrts|x", ""] {
            assert!(
                !is_old_token(&entry(other, NOW - 900 * DAY), NOW),
                "{other}"
            );
        }
    }

    #[test]
    fn a_look_counts_the_old_tokens_and_changes_nothing() {
        let full = Fake::new(900, MIXED);
        let before = full.names();
        assert_eq!(
            look(&full, NOW),
            Vault {
                refused: Some(FULL),
                old: 2,
                bytes: 500,
            }
        );
        assert_eq!(full.names(), before);
        let roomy = Fake::new(5000, MIXED);
        assert_eq!(look(&roomy, NOW).refused, None);
        assert_eq!(roomy.names(), before);
    }

    #[test]
    fn freeing_a_full_vault_removes_only_the_old_tokens_and_tries_again() {
        let full = Fake::new(900, MIXED);
        assert_eq!(
            free(&full, NOW),
            Freed {
                removed: 2,
                kept: 0,
                vault: Vault::default(),
            }
        );
        assert_eq!(
            full.names(),
            [
                "XblGrts|new",
                "Xbl|a",
                "xblgrts|a",
                "mail XblGrts|a",
                "XblGrts",
                "git"
            ]
        );
    }

    #[test]
    fn a_vault_that_saves_again_loses_nothing() {
        let roomy = Fake::new(5000, MIXED);
        let before = roomy.names();
        let freed = free(&roomy, NOW);
        assert_eq!((freed.removed, freed.kept), (0, 0));
        assert_eq!(freed.vault.refused, None);
        assert_eq!(roomy.names(), before);
    }

    #[test]
    fn a_vault_still_full_after_freeing_says_so() {
        let full = Fake::new(100, MIXED);
        let freed = free(&full, NOW);
        assert_eq!((freed.removed, freed.kept), (2, 0));
        assert_eq!(
            freed.vault,
            Vault {
                refused: Some(FULL),
                old: 0,
                bytes: 0,
            }
        );
        let mut stuck = Fake::new(100, MIXED);
        stuck.locked = "XblGrts|b";
        let freed = free(&stuck, NOW);
        assert_eq!((freed.removed, freed.kept), (1, 1));
        assert_eq!((freed.vault.old, freed.vault.bytes), (1, 200));
        assert_eq!(freed.vault.refused, Some(FULL));
    }

    #[test]
    fn tests_never_reach_the_vault_of_this_pc() {
        assert_eq!(seen(), None);
        assert!(free_old_tokens().is_err());
    }
}
