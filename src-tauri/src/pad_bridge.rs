use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

const DLL: &[u8] = include_bytes!(env!("PAD_BRIDGE_DLL"));
pub const FILE: &str = "xinput1_4.dll";
const MARKER: &[u8] = b"VILAUNCHER-PAD-BRIDGE/";
const LIST: &str = "pad-bridge-folders.txt";
const X64: u16 = 0x8664;

static ON: AtomicBool = AtomicBool::new(false);

pub fn configure(on: bool) {
    ON.store(on, Ordering::Relaxed);
}

pub fn available() -> bool {
    !DLL.is_empty()
}

fn ours(bytes: &[u8]) -> bool {
    bytes.windows(MARKER.len()).any(|w| w == MARKER)
}

fn machine(program: &Path) -> Option<u16> {
    use std::io::Read;
    let mut head = [0u8; 4096];
    let mut file = std::fs::File::open(program).ok()?;
    let len = file.read(&mut head).ok()?;
    machine_of(&head[..len])
}

fn machine_of(head: &[u8]) -> Option<u16> {
    if head.get(..2)? != b"MZ" {
        return None;
    }
    let pe = u32::from_le_bytes(head.get(0x3C..0x40)?.try_into().ok()?) as usize;
    if head.get(pe..pe + 4)? != b"PE\0\0" {
        return None;
    }
    Some(u16::from_le_bytes(
        head.get(pe + 4..pe + 6)?.try_into().ok()?,
    ))
}

pub fn prepare(program: &Path, workspace: &Path, bases: &[PathBuf]) -> Option<String> {
    prepare_in(program, workspace, bases, ON.load(Ordering::Relaxed), DLL)
}

#[cfg(test)]
fn prepare_with(program: &Path, workspace: &Path, on: bool, dll: &[u8]) -> Option<String> {
    prepare_in(program, workspace, &[workspace.to_path_buf()], on, dll)
}

fn prepare_in(
    program: &Path,
    workspace: &Path,
    bases: &[PathBuf],
    on: bool,
    dll: &[u8],
) -> Option<String> {
    if dll.is_empty() {
        return None;
    }
    let dir = program.parent()?;
    if !on {
        return remove(dir).then(|| {
            "PS4/PS5 controllers: the bridge is off; removed it from the program's folder.".into()
        });
    }
    if !bases.iter().any(|base| dir.starts_with(base)) {
        return Some(
            "PS4/PS5 controllers: this program is outside the launcher's folder, so the controller bridge is not put beside it.".into(),
        );
    }
    if machine(program) != Some(X64) {
        remove(dir);
        return Some(
            "PS4/PS5 controllers: this program is not a 64-bit x86 program, so the controller bridge is not used.".into(),
        );
    }
    let path = dir.join(FILE);
    let existing = std::fs::read(&path).ok();
    if let Some(bytes) = &existing {
        if !ours(bytes) {
            return Some(format!(
                "PS4/PS5 controllers: this program already has its own {FILE}, so it is left as it is and the launcher's controller bridge is not used."
            ));
        }
    }
    if existing.as_deref() == Some(dll) {
        return None;
    }
    let partial = dir.join(format!("{FILE}.vilauncher-new"));
    let written = std::fs::write(&partial, dll).and_then(|_| std::fs::rename(&partial, &path));
    Some(match written {
        Ok(()) => {
            remember(workspace, dir);
            "PS4/PS5 controllers: put the launcher's controller bridge beside the program; DualShock 4 and DualSense pads play as Xbox pads.".into()
        }
        Err(error) => {
            let _ = std::fs::remove_file(&partial);
            format!("PS4/PS5 controllers: could not put the bridge beside the program ({error}). PS pads only work if the game reads them itself.")
        }
    })
}

fn remove(dir: &Path) -> bool {
    let path = dir.join(FILE);
    match std::fs::read(&path) {
        Ok(bytes) if ours(&bytes) => std::fs::remove_file(&path).is_ok(),
        _ => false,
    }
}

fn folders(workspace: &Path) -> Vec<PathBuf> {
    std::fs::read_to_string(workspace.join(LIST))
        .unwrap_or_default()
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(PathBuf::from)
        .collect()
}

fn write_folders(workspace: &Path, list: &[PathBuf]) {
    let path = workspace.join(LIST);
    if list.is_empty() {
        let _ = std::fs::remove_file(path);
        return;
    }
    let text: String = list
        .iter()
        .map(|dir| format!("{}\n", dir.display()))
        .collect();
    let _ = std::fs::write(path, text);
}

fn remember(workspace: &Path, dir: &Path) {
    let mut list = folders(workspace);
    if !list.iter().any(|known| known == dir) {
        list.push(dir.to_path_buf());
        write_folders(workspace, &list);
    }
}

pub fn remove_placed(workspace: &Path, roots: &[PathBuf]) -> usize {
    let mut removed = 0;
    let mut kept = Vec::new();
    for dir in folders(workspace) {
        if roots.is_empty() || roots.iter().any(|root| dir.starts_with(root)) {
            if remove(&dir) {
                removed += 1;
            }
        } else {
            kept.push(dir);
        }
    }
    write_folders(workspace, &kept);
    removed
}

#[cfg(test)]
mod tests {
    use super::*;

    fn workspace(name: &str, machine: u16) -> (PathBuf, PathBuf) {
        let root = std::env::temp_dir().join(format!(
            "vilauncher-pad-bridge-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        let dir = root.join("target").join("project");
        std::fs::create_dir_all(&dir).unwrap();
        let program = dir.join("victory.exe");
        std::fs::write(&program, pe(machine)).unwrap();
        (root, program)
    }

    fn pe(machine: u16) -> Vec<u8> {
        let mut head = vec![0u8; 0x100];
        head[..2].copy_from_slice(b"MZ");
        head[0x3C..0x40].copy_from_slice(&0x80u32.to_le_bytes());
        head[0x80..0x84].copy_from_slice(b"PE\0\0");
        head[0x84..0x86].copy_from_slice(&machine.to_le_bytes());
        head
    }

    const BRIDGE: &[u8] = b"MZ...VILAUNCHER-PAD-BRIDGE/1...";

    #[test]
    fn reads_the_machine_from_the_pe_header() {
        assert_eq!(machine_of(&pe(X64)), Some(X64));
        assert_eq!(machine_of(&pe(0x014C)), Some(0x014C));
        assert_eq!(machine_of(b"MZ"), None);
        assert_eq!(machine_of(b"not a program"), None);
    }

    #[test]
    fn puts_the_bridge_and_keeps_it_current() {
        let (root, program) = workspace("put", X64);
        let dir = program.parent().unwrap();
        assert!(prepare_with(&program, &root, true, BRIDGE).is_some());
        assert_eq!(std::fs::read(dir.join(FILE)).unwrap(), BRIDGE);
        assert_eq!(folders(&root), [dir.to_path_buf()]);
        assert_eq!(prepare_with(&program, &root, true, BRIDGE), None);
        let newer = b"MZ...VILAUNCHER-PAD-BRIDGE/2...";
        assert!(prepare_with(&program, &root, true, newer).is_some());
        assert_eq!(std::fs::read(dir.join(FILE)).unwrap(), newer);
        assert!(!dir.join(format!("{FILE}.vilauncher-new")).exists());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn off_by_default_and_off_removes_it() {
        assert!(!ON.load(Ordering::Relaxed));
        let (root, program) = workspace("off", X64);
        assert_eq!(prepare_with(&program, &root, false, BRIDGE), None);
        prepare_with(&program, &root, true, BRIDGE);
        assert!(prepare_with(&program, &root, false, BRIDGE).is_some());
        assert!(!program.with_file_name(FILE).exists());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn only_x64_programs_inside_the_workspace() {
        let (root, program) = workspace("arch", 0x014C);
        assert!(prepare_with(&program, &root, true, BRIDGE).is_some());
        assert!(!program.with_file_name(FILE).exists());
        std::fs::write(&program, pe(0xAA64)).unwrap();
        prepare_with(&program, &root, true, BRIDGE);
        assert!(!program.with_file_name(FILE).exists());
        std::fs::write(&program, pe(X64)).unwrap();
        let elsewhere = root.join("target");
        assert!(prepare_with(&program, &elsewhere.join("other"), true, BRIDGE).is_some());
        assert!(!program.with_file_name(FILE).exists());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_project_s_own_xinput_is_left_alone() {
        let (root, program) = workspace("own", X64);
        let path = program.with_file_name(FILE);
        std::fs::write(&path, b"MZ someone else's").unwrap();
        assert!(prepare_with(&program, &root, true, BRIDGE).is_some());
        assert_eq!(prepare_with(&program, &root, false, BRIDGE), None);
        assert_eq!(remove_placed(&root, &[]), 0);
        assert_eq!(std::fs::read(&path).unwrap(), b"MZ someone else's");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn removes_it_from_every_folder_or_one_project_s() {
        let (root, first) = workspace("sweep", X64);
        let second_dir = root.join("repos").join("other");
        std::fs::create_dir_all(&second_dir).unwrap();
        let second = second_dir.join("game.exe");
        std::fs::write(&second, pe(X64)).unwrap();
        prepare_with(&first, &root, true, BRIDGE);
        prepare_with(&second, &root, true, BRIDGE);
        assert_eq!(folders(&root).len(), 2);
        assert_eq!(remove_placed(&root, &[root.join("repos").join("other")]), 1);
        assert!(!second.with_file_name(FILE).exists());
        assert!(first.with_file_name(FILE).exists());
        assert_eq!(remove_placed(&root, &[]), 1);
        assert!(!first.with_file_name(FILE).exists());
        assert!(!root.join(LIST).exists());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn no_bridge_changes_nothing() {
        let (root, program) = workspace("none", X64);
        assert_eq!(prepare_with(&program, &root, true, b""), None);
        assert!(!program.with_file_name(FILE).exists());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_windows_launcher_carries_a_marked_bridge() {
        if cfg!(windows) {
            assert!(available());
            assert!(ours(DLL));
        }
    }
}
