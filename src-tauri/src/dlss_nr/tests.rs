use super::*;
use std::io::Cursor;

fn nothing(_: u64, _: u64, _: bool) {}

fn never() -> bool {
    false
}

fn always() -> bool {
    true
}

fn hush(_: String) {}

fn quiet() -> Watch<'static> {
    Watch {
        progress: &nothing,
        stopped: &never,
        say: &hush,
    }
}

fn scratch(name: &str) -> PathBuf {
    let base = std::env::temp_dir();
    let base = if cfg!(windows) {
        base
    } else {
        fs::canonicalize(&base).unwrap_or(base)
    };
    let dir = base.join(format!("dvr-nr-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn link(target: &Path, at: &Path) -> bool {
    #[cfg(windows)]
    {
        std::process::Command::new("cmd")
            .arg("/C")
            .arg("mklink")
            .arg("/J")
            .arg(at)
            .arg(target)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .is_ok_and(|status| status.success())
            && at.is_dir()
    }
    #[cfg(not(windows))]
    {
        std::os::unix::fs::symlink(target, at).is_ok()
    }
}

fn unlink(at: &Path) {
    if cfg!(windows) {
        let _ = fs::remove_dir(at);
    } else {
        let _ = fs::remove_file(at);
    }
}

fn sha(bytes: &[u8]) -> &'static str {
    Box::leak(hex(ring::digest::digest(&ring::digest::SHA256, bytes).as_ref()).into_boxed_str())
}

fn payload(seed: u32, len: usize) -> Vec<u8> {
    let mut x = seed;
    (0..len)
        .map(|i| {
            x = x.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            if i % 3 == 0 {
                (x >> 16) as u8
            } else {
                b'a' + (i % 7) as u8
            }
        })
        .collect()
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = !0u32;
    for byte in data {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

fn deflated(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    for (name, bytes) in files {
        writer.start_file(*name, options).unwrap();
        writer.write_all(bytes).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

fn zip64(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    let mut central: Vec<u8> = Vec::new();
    for (name, data) in files {
        let offset = out.len() as u64;
        let size = data.len() as u64;
        let crc = crc32(data);
        let name_len = name.len() as u16;
        out.extend(0x0403_4b50u32.to_le_bytes());
        out.extend(45u16.to_le_bytes());
        out.extend(0u16.to_le_bytes());
        out.extend(0u16.to_le_bytes());
        out.extend(0u32.to_le_bytes());
        out.extend(crc.to_le_bytes());
        out.extend(u32::MAX.to_le_bytes());
        out.extend(u32::MAX.to_le_bytes());
        out.extend(name_len.to_le_bytes());
        out.extend(20u16.to_le_bytes());
        out.extend(name.as_bytes());
        out.extend(1u16.to_le_bytes());
        out.extend(16u16.to_le_bytes());
        out.extend(size.to_le_bytes());
        out.extend(size.to_le_bytes());
        out.extend(*data);
        central.extend(0x0201_4b50u32.to_le_bytes());
        central.extend(45u16.to_le_bytes());
        central.extend(45u16.to_le_bytes());
        central.extend(0u16.to_le_bytes());
        central.extend(0u16.to_le_bytes());
        central.extend(0u32.to_le_bytes());
        central.extend(crc.to_le_bytes());
        central.extend(u32::MAX.to_le_bytes());
        central.extend(u32::MAX.to_le_bytes());
        central.extend(name_len.to_le_bytes());
        central.extend(28u16.to_le_bytes());
        central.extend(0u16.to_le_bytes());
        central.extend(0u16.to_le_bytes());
        central.extend(0u16.to_le_bytes());
        central.extend(0u32.to_le_bytes());
        central.extend(u32::MAX.to_le_bytes());
        central.extend(name.as_bytes());
        central.extend(1u16.to_le_bytes());
        central.extend(24u16.to_le_bytes());
        central.extend(size.to_le_bytes());
        central.extend(size.to_le_bytes());
        central.extend(offset.to_le_bytes());
    }
    let count = files.len() as u64;
    let central_at = out.len() as u64;
    let central_len = central.len() as u64;
    out.extend(&central);
    let record_at = out.len() as u64;
    out.extend(0x0606_4b50u32.to_le_bytes());
    out.extend(44u64.to_le_bytes());
    out.extend(45u16.to_le_bytes());
    out.extend(45u16.to_le_bytes());
    out.extend(0u32.to_le_bytes());
    out.extend(0u32.to_le_bytes());
    out.extend(count.to_le_bytes());
    out.extend(count.to_le_bytes());
    out.extend(central_len.to_le_bytes());
    out.extend(central_at.to_le_bytes());
    out.extend(0x0706_4b50u32.to_le_bytes());
    out.extend(0u32.to_le_bytes());
    out.extend(record_at.to_le_bytes());
    out.extend(1u32.to_le_bytes());
    out.extend(0x0605_4b50u32.to_le_bytes());
    out.extend(0u16.to_le_bytes());
    out.extend(0u16.to_le_bytes());
    out.extend(0xFFFFu16.to_le_bytes());
    out.extend(0xFFFFu16.to_le_bytes());
    out.extend(u32::MAX.to_le_bytes());
    out.extend(u32::MAX.to_le_bytes());
    out.extend(0u16.to_le_bytes());
    out
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Ranges,
    Ignores,
    Refuses,
}

struct Memory {
    bytes: Vec<u8>,
    mode: Mode,
    sent: Cell<u64>,
    wholes: Cell<u32>,
}

impl Memory {
    fn new(bytes: Vec<u8>, mode: Mode) -> Memory {
        Memory {
            bytes,
            mode,
            sent: Cell::new(0),
            wholes: Cell::new(0),
        }
    }

    fn archive(&self) -> Archive {
        Archive {
            url: "memory",
            size: self.bytes.len() as u64,
            sha256: sha(&self.bytes),
        }
    }
}

impl Source for Memory {
    fn range(&self, from: u64, to: u64) -> Result<Answer, Failure> {
        let len = self.bytes.len() as u64;
        match self.mode {
            Mode::Ranges => {
                if from >= len || to < from {
                    return Err(Failure::new("changed"));
                }
                let part = self.bytes[from as usize..=to.min(len - 1) as usize].to_vec();
                self.sent.set(self.sent.get() + part.len() as u64);
                Ok(Answer::Part {
                    total: len,
                    body: Box::new(Cursor::new(part)),
                })
            }
            Mode::Ignores => Ok(Answer::Whole {
                body: Box::new(Cursor::new(self.bytes.clone())),
            }),
            Mode::Refuses => Ok(Answer::Refused),
        }
    }

    fn whole(&self) -> Result<Box<dyn Read + Send>, Failure> {
        self.wholes.set(self.wholes.get() + 1);
        self.sent.set(self.sent.get() + self.bytes.len() as u64);
        Ok(Box::new(Cursor::new(self.bytes.clone())))
    }
}

fn package(member: &'static str, data: &[u8], signed: bool) -> Package {
    Package {
        id: "test",
        folder: if signed { "dlss" } else { "dlss-nr-compat" },
        member,
        sha256: sha(data),
        size: data.len() as u64,
        download: 0,
        signed,
    }
}

fn larp() -> Option<&'static Profile> {
    crate::launch_profile::for_program(Path::new("x/larp.exe"))
}

const MEMBER: &str = "OptiScaler/streamline/nvngx_dlssnr.dll";

fn archive_with(data: &[u8], filler: usize) -> Vec<u8> {
    deflated(&[
        ("HOW-TO-INSTALL.txt", b"Copy the files next to the game."),
        ("filler.bin", &payload(7, filler)),
        (MEMBER, data),
        (DLL, &payload(9, 4096)),
    ])
}

#[test]
fn the_pins_are_the_released_files_and_the_unsigned_one_stays_off_the_dlss_folder() {
    assert!(ARCHIVE
        .url
        .starts_with("https://github.com/ShyVortex/dlss-unlocked/releases/download/"));
    for pin in [ARCHIVE.sha256, SIGNED.sha256, COMPAT.sha256] {
        assert_eq!(pin.len(), 64);
        assert!(pin
            .chars()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()));
    }
    for package in PACKAGES {
        assert!(package.size <= MAX_MEMBER);
        assert!(package.download < ARCHIVE.size);
        assert!(package.member.ends_with(DLL));
    }
    assert_eq!((SIGNED.signed, COMPAT.signed), (true, false));
    assert_eq!(SIGNED.folder, "dlss");
    assert_ne!(COMPAT.folder, SIGNED.folder);
    assert_eq!(COMPAT.size, MAX_MEMBER);
}

#[test]
fn cards_are_sorted_into_rtx_50_and_rtx_20_to_40() {
    for name in [
        "NVIDIA GeForce RTX 5090",
        "NVIDIA GeForce RTX 5050 Laptop GPU",
        "NVIDIA GeForce RTX 5070 Ti",
        "NVIDIA RTX PRO 6000 Blackwell Workstation Edition",
        "NVIDIA RTX PRO 2000 Blackwell Generation Laptop GPU",
    ] {
        assert_eq!(card(name), Some(Card::Rtx50), "{name}");
    }
    for name in [
        "NVIDIA GeForce RTX 2060",
        "NVIDIA GeForce RTX 2050",
        "NVIDIA GeForce RTX 3060 Laptop GPU",
        "NVIDIA GeForce RTX 4090 D",
        "NVIDIA GeForce RTX 4060Ti",
        "NVIDIA RTX A4000",
        "NVIDIA RTX 4000 SFF Ada Generation",
        "NVIDIA RTX A2000 8GB Laptop GPU",
    ] {
        assert_eq!(card(name), Some(Card::Rtx20To40), "{name}");
    }
    for name in [
        "NVIDIA GeForce GTX 1660 Ti",
        "NVIDIA GeForce RTX 6090",
        "NVIDIA GeForce RTX 1080",
        "NVIDIA Quadro RTX 5000",
        "NVIDIA RTX 7000 Ada Generation",
        "AMD Radeon RX 7800 XT",
        "",
    ] {
        assert_eq!(card(name), None, "{name}");
    }
}

#[test]
fn the_package_follows_the_card_and_the_driver() {
    let gpu = |nvidia: bool, name: &str, driver: Option<(u32, u32)>| Gpu {
        nvidia,
        name: name.to_owned(),
        driver,
    };
    let pc = |gpus: Vec<Gpu>| Pc {
        windows: true,
        wine: false,
        gpus,
    };
    let picked = |pc: &Pc| choose(pc).map(|(package, gpu)| (package.id, gpu.name.clone()));
    let rtx50 = gpu(true, "NVIDIA GeForce RTX 5080", Some((612, 3)));
    let rtx40 = gpu(true, "NVIDIA GeForce RTX 4070", Some((610, 88)));
    assert_eq!(
        picked(&pc(vec![rtx50.clone()])),
        Ok(("dlss-nr", rtx50.name.clone()))
    );
    assert_eq!(
        picked(&pc(vec![rtx40.clone()])),
        Ok(("dlss-nr-compat", rtx40.name.clone()))
    );
    assert_eq!(
        picked(&pc(vec![
            gpu(false, "Intel(R) UHD Graphics 770", None),
            rtx40.clone(),
            rtx50.clone()
        ])),
        Ok(("dlss-nr", rtx50.name.clone()))
    );
    assert_eq!(
        picked(&pc(vec![gpu(true, "NVIDIA GeForce RTX 5060", None)])),
        Ok(("dlss-nr", "NVIDIA GeForce RTX 5060".to_owned()))
    );
    assert_eq!(
        picked(&pc(vec![gpu(
            true,
            "NVIDIA GeForce RTX 3070",
            Some((566, 36))
        )])),
        Err(Unavailable::OldDriver {
            card: "NVIDIA GeForce RTX 3070".into(),
            found: "566.36".into()
        })
    );
    assert_eq!(
        picked(&pc(vec![gpu(
            true,
            "NVIDIA GeForce RTX 5070",
            Some((610, 87))
        )])),
        Err(Unavailable::OldDriver {
            card: "NVIDIA GeForce RTX 5070".into(),
            found: "610.87".into()
        })
    );
    assert_eq!(
        picked(&pc(vec![gpu(true, "NVIDIA GeForce RTX 4060", None)])),
        Err(Unavailable::NoDriver {
            card: "NVIDIA GeForce RTX 4060".into()
        })
    );
    assert_eq!(
        picked(&pc(vec![gpu(
            true,
            "NVIDIA GeForce GTX 1660 SUPER",
            Some((620, 1))
        )])),
        Err(Unavailable::NotRtx {
            card: "NVIDIA GeForce GTX 1660 SUPER".into()
        })
    );
    assert_eq!(
        picked(&pc(vec![gpu(false, "AMD Radeon RX 7800 XT", None)])),
        Err(Unavailable::NoNvidia {
            card: Some("AMD Radeon RX 7800 XT".into())
        })
    );
    assert_eq!(
        picked(&pc(Vec::new())),
        Err(Unavailable::NoNvidia { card: None })
    );
    let mut linux = pc(vec![rtx50.clone()]);
    linux.windows = false;
    assert_eq!(picked(&linux), Err(Unavailable::NotWindows));
    let mut wine = pc(vec![rtx50]);
    wine.wine = true;
    assert_eq!(picked(&wine), Err(Unavailable::Wine));
    assert_eq!(driver_text((610, 8)), "610.08");
}

#[test]
fn content_ranges_are_read_as_servers_send_them() {
    assert_eq!(
        content_range("bytes 745274518-745405589/745405590"),
        Some((745_274_518, 745_405_589, 745_405_590))
    );
    assert_eq!(content_range(" bytes 0-0/12 "), Some((0, 0, 12)));
    assert_eq!(content_range("bytes 0-9/*"), None);
    assert_eq!(content_range("items 0-9/10"), None);
    assert_eq!(content_range(""), None);
}

#[test]
fn one_member_is_read_by_ranges_without_the_rest_of_the_archive() {
    let root = scratch("ranges");
    let data = payload(1, 300_000);
    let memory = Memory::new(archive_with(&data, 2_000_000), Mode::Ranges);
    let archive = memory.archive();
    let part = root.join(PART);
    let fetched = fetch(
        &memory,
        &archive,
        &package(MEMBER, &data, true),
        &part,
        &root.join("work"),
        &quiet(),
    )
    .unwrap();
    assert!(!fetched.whole);
    assert_eq!(memory.wholes.get(), 0);
    assert_eq!(fs::read(&part).unwrap(), data);
    assert!(
        fetched.bytes < archive.size / 3,
        "{} of {}",
        fetched.bytes,
        archive.size
    );
    assert!(fetched.bytes <= memory.sent.get());
    assert!(!root.join("work").exists());
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn zip64_archives_are_read_by_ranges_too() {
    let root = scratch("zip64");
    let data = payload(2, 70_000);
    let filler = payload(3, 300_000);
    let bytes = zip64(&[
        ("filler.bin", &filler),
        (DLL, &data),
        ("notes.txt", b"openNR"),
    ]);
    let full = bytes.clone();
    let tail_start = bytes.len() as u64 - 50;
    let mut asked = Vec::new();
    let found = directory(
        &bytes[tail_start as usize..],
        tail_start,
        bytes.len() as u64,
        &mut |from, to| {
            asked.push((from, to));
            Ok(full[from as usize..=to as usize].to_vec())
        },
    )
    .unwrap_or_else(|_| panic!("the ZIP64 directory was not read"));
    assert_eq!(
        asked.len(),
        2,
        "the ZIP64 record and the directory come by their own ranges"
    );
    let entry = found.entries.iter().find(|e| e.name == DLL).unwrap();
    assert_eq!(
        (entry.size, entry.compressed, entry.method),
        (70_000, 70_000, 0)
    );
    assert!(entry.offset > 300_000);
    assert_eq!(found.entries.len(), 3);
    let memory = Memory::new(bytes, Mode::Ranges);
    let archive = memory.archive();
    let part = root.join(PART);
    let fetched = fetch(
        &memory,
        &archive,
        &package(DLL, &data, false),
        &part,
        &root.join("work"),
        &quiet(),
    )
    .unwrap();
    assert!(!fetched.whole);
    assert_eq!(fs::read(&part).unwrap(), data);
    assert!(fetched.bytes < archive.size / 2);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn a_member_that_misses_its_pin_never_replaces_the_installed_file() {
    let root = scratch("pin");
    let data = payload(4, 200_000);
    let memory = Memory::new(archive_with(&data, 50_000), Mode::Ranges);
    let archive = memory.archive();
    let at = Place {
        dir: root.join("port").join("dlss"),
        shared: false,
        search: vec![root.join("port")],
    };
    fs::create_dir_all(&at.dir).unwrap();
    fs::write(at.dir.join(DLL), b"original").unwrap();
    let record = root.join("record.txt");
    let wrong = Package {
        sha256: sha(b"something else"),
        ..package(MEMBER, &data, true)
    };
    let failure = install(
        &memory,
        &archive,
        &wrong,
        &at,
        &root.join("work"),
        &record,
        &quiet(),
    )
    .unwrap_err();
    assert_eq!(failure.code, "hash");
    assert_eq!(fs::read(at.dir.join(DLL)).unwrap(), b"original");
    assert!(!at.dir.join(PART).exists());
    assert!(!record.exists());
    let right = package(MEMBER, &data, true);
    assert_eq!(state(&at.dir, &right, &record), State::Changed);
    let fetched = install(
        &memory,
        &archive,
        &right,
        &at,
        &root.join("work"),
        &record,
        &quiet(),
    )
    .unwrap();
    assert!(!fetched.whole);
    assert_eq!(fs::read(at.dir.join(DLL)).unwrap(), data);
    assert!(!at.dir.join(PART).exists());
    assert!(fs::read_to_string(&record).unwrap().contains(right.sha256));
    assert_eq!(state(&at.dir, &right, &record), State::Installed);
    fs::write(at.dir.join(DLL), payload(5, 200_000)).unwrap();
    assert_eq!(state(&at.dir, &right, &record), State::Changed);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn a_changed_release_is_refused_before_its_member_is_downloaded() {
    let root = scratch("changed");
    let data = payload(6, 400_000);
    let memory = Memory::new(archive_with(&data, 1_000_000), Mode::Ranges);
    let archive = memory.archive();
    let part = root.join(PART);
    let work = root.join("work");
    let other_size = Package {
        size: data.len() as u64 + 1,
        ..package(MEMBER, &data, true)
    };
    let failure = fetch(&memory, &archive, &other_size, &part, &work, &quiet()).unwrap_err();
    assert_eq!(failure.code, "changed");
    assert!(
        memory.sent.get() <= TAIL,
        "{} bytes sent",
        memory.sent.get()
    );
    let missing = package("not/in/the/release.dll", &data, true);
    assert_eq!(
        fetch(&memory, &archive, &missing, &part, &work, &quiet())
            .unwrap_err()
            .code,
        "changed"
    );
    let grown = Archive {
        size: archive.size + 1,
        ..archive
    };
    assert_eq!(
        fetch(
            &memory,
            &grown,
            &package(MEMBER, &data, true),
            &part,
            &work,
            &quiet()
        )
        .unwrap_err()
        .code,
        "changed"
    );
    assert!(!part.exists());
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn the_whole_archive_is_used_when_ranges_are_not_honoured() {
    let root = scratch("whole");
    let data = payload(8, 150_000);
    let bytes = archive_with(&data, 300_000);
    let part = root.join(PART);
    let work = root.join("work");
    for mode in [Mode::Ignores, Mode::Refuses] {
        let memory = Memory::new(bytes.clone(), mode);
        let archive = memory.archive();
        let fetched = fetch(
            &memory,
            &archive,
            &package(MEMBER, &data, true),
            &part,
            &work,
            &quiet(),
        )
        .unwrap();
        assert!(fetched.whole);
        assert_eq!(memory.wholes.get(), 1);
        assert_eq!(fs::read(&part).unwrap(), data);
        assert!(fetched.bytes >= archive.size);
        assert!(!work.exists(), "the downloaded archive is deleted");
        fs::remove_file(&part).unwrap();
        let unpinned = Archive {
            sha256: sha(b"another release"),
            ..archive
        };
        let failure = fetch(
            &memory,
            &unpinned,
            &package(MEMBER, &data, true),
            &part,
            &work,
            &quiet(),
        )
        .unwrap_err();
        assert_eq!(failure.code, "changed");
        assert!(!work.exists());
        assert!(!part.exists());
    }
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn stop_ends_the_download_and_keeps_nothing() {
    let root = scratch("stop");
    let data = payload(10, 120_000);
    let memory = Memory::new(archive_with(&data, 100_000), Mode::Ranges);
    let archive = memory.archive();
    let at = Place {
        dir: root.join("dlss"),
        shared: false,
        search: vec![root.clone()],
    };
    let watch = Watch {
        progress: &nothing,
        stopped: &always,
        say: &hush,
    };
    let failure = install(
        &memory,
        &archive,
        &package(MEMBER, &data, true),
        &at,
        &root.join("work"),
        &root.join("record.txt"),
        &watch,
    )
    .unwrap_err();
    assert_eq!(failure.code, STOPPED);
    assert!(!at.dir.join(DLL).exists());
    assert!(!at.dir.join(PART).exists());
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn the_signed_file_goes_where_larp_looks_for_dlss_and_the_unsigned_one_beside_the_program() {
    let root = scratch("place");
    let bin = root.join("port").join("bin");
    let kits = root.join("kits");
    fs::create_dir_all(&bin).unwrap();
    fs::write(bin.join("vodka.exe"), b"MZ").unwrap();
    let mut port = Port {
        exe: bin.join("vodka.exe"),
        kits: kits.clone(),
        extras: Vec::new(),
        profile: larp(),
        model: None,
    };
    let signed = place(&SIGNED, &port);
    assert_eq!(signed.dir, kits.join("dlss"));
    assert!(signed.shared);
    let compat = place(&COMPAT, &port);
    assert_eq!(compat.dir, bin.join("dlss-nr-compat"));
    assert!(!compat.shared);
    assert!(compat.search.contains(&bin) && compat.search.contains(&kits.join("dlss")));
    assert!(!compat.search.contains(&compat.dir));
    fs::write(bin.join("nvngx_dlss.dll"), b"MZ").unwrap();
    assert_eq!(place(&SIGNED, &port).dir, bin);
    fs::remove_file(bin.join("nvngx_dlss.dll")).unwrap();
    fs::create_dir_all(bin.join("dlss")).unwrap();
    let beside = place(&SIGNED, &port);
    assert_eq!(beside.dir, bin.join("dlss"));
    assert!(!beside.shared);
    port.profile = None;
    fs::remove_dir(bin.join("dlss")).unwrap();
    assert_eq!(place(&SIGNED, &port).dir, bin.join("dlss"));
    port.model = Some(root.join("chosen"));
    assert_eq!(place(&SIGNED, &port).dir, root.join("chosen"));
    assert_eq!(place(&COMPAT, &port).dir, bin.join("dlss-nr-compat"));
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn linked_folders_and_one_folder_for_both_files_are_refused() {
    let root = scratch("links");
    let real = root.join("real");
    let bin = root.join("port").join("bin");
    fs::create_dir_all(&real).unwrap();
    fs::create_dir_all(&bin).unwrap();
    fs::write(bin.join("vodka.exe"), b"MZ").unwrap();
    let mut port = Port {
        exe: bin.join("vodka.exe"),
        kits: root.join("kits"),
        extras: Vec::new(),
        profile: larp(),
        model: None,
    };
    assert_eq!(blocked(&COMPAT, &place(&COMPAT, &port)), None);
    assert_eq!(blocked(&SIGNED, &place(&SIGNED, &port)), None);
    let compat = bin.join("dlss-nr-compat");
    assert!(link(&real, &compat), "a test link could not be made");
    assert_eq!(
        blocked(&COMPAT, &place(&COMPAT, &port)),
        Some(Blocked::Linked {
            path: compat.display().to_string()
        })
    );
    fs::write(compat.join(DLL), b"x").unwrap();
    assert!(remove(&port, &root.join("record.txt")).is_err());
    assert!(
        real.join(DLL).is_file(),
        "nothing is removed through a link"
    );
    unlink(&compat);
    assert!(real.join(DLL).is_file());
    let linked_port = root.join("linked-port");
    assert!(link(&root.join("port"), &linked_port));
    let through = Port {
        exe: linked_port.join("bin").join("vodka.exe"),
        ..port.clone()
    };
    assert_eq!(
        blocked(&SIGNED, &place(&SIGNED, &through)),
        Some(Blocked::Linked {
            path: linked_port.display().to_string()
        })
    );
    unlink(&linked_port);
    assert!(bin.join("vodka.exe").is_file());
    fs::create_dir_all(&compat).unwrap();
    port.model = Some(compat.clone());
    assert_eq!(
        blocked(&COMPAT, &place(&COMPAT, &port)),
        Some(Blocked::SameFolder {
            path: compat.display().to_string()
        })
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn folders_off_a_local_drive_are_refused() {
    let far = if cfg!(windows) {
        PathBuf::from(r"\\server\share\port\bin\vodka.exe")
    } else {
        PathBuf::from("port/bin/vodka.exe")
    };
    let kits = scratch("far");
    let port = Port {
        exe: far,
        kits: kits.clone(),
        extras: Vec::new(),
        profile: None,
        model: None,
    };
    assert!(matches!(
        blocked(&COMPAT, &place(&COMPAT, &port)),
        Some(Blocked::NotLocal { .. })
    ));
    assert!(local(&kits));
    let _ = fs::remove_dir_all(&kits);
}

#[test]
fn remove_takes_away_only_dlss_5_and_the_empty_compat_folder() {
    let root = scratch("remove");
    let bin = root.join("bin");
    let kits = root.join("kits");
    fs::create_dir_all(bin.join("dlss-nr-compat")).unwrap();
    fs::create_dir_all(kits.join("dlss")).unwrap();
    fs::write(bin.join("vodka.exe"), b"MZ").unwrap();
    fs::write(bin.join("dlss-nr-compat").join(DLL), b"x").unwrap();
    fs::write(kits.join("dlss").join(DLL), b"x").unwrap();
    fs::write(kits.join("dlss").join("nvngx_dlss.dll"), b"x").unwrap();
    let port = Port {
        exe: bin.join("vodka.exe"),
        kits: kits.clone(),
        extras: Vec::new(),
        profile: larp(),
        model: None,
    };
    let record = root.join("record.txt");
    assert_eq!(
        remove(&port, &record).unwrap(),
        ["dlss-nr", "dlss-nr-compat"]
    );
    assert!(!bin.join("dlss-nr-compat").exists());
    assert!(kits.join("dlss").join("nvngx_dlss.dll").is_file());
    assert!(!kits.join("dlss").join(DLL).exists());
    assert!(bin.join("vodka.exe").is_file());
    assert!(remove(&port, &record).unwrap().is_empty());
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn the_view_names_the_package_or_why_there_is_none() {
    let root = scratch("view");
    let bin = root.join("bin");
    fs::create_dir_all(&bin).unwrap();
    fs::write(bin.join("vodka.exe"), b"MZ").unwrap();
    let port = Port {
        exe: bin.join("vodka.exe"),
        kits: root.join("kits"),
        extras: Vec::new(),
        profile: larp(),
        model: None,
    };
    let record = root.join("record.txt");
    let rtx50 = Pc {
        windows: true,
        wine: false,
        gpus: vec![Gpu {
            nvidia: true,
            name: "NVIDIA GeForce RTX 5070".into(),
            driver: Some((612, 3)),
        }],
    };
    let shown = view(&port, &rtx50, true, false, &record);
    assert_eq!(shown.package, Some("dlss-nr"));
    assert_eq!(shown.state, State::Missing);
    assert_eq!(shown.download, SIGNED.download);
    assert!(shown.shared);
    assert_eq!(
        shown.folder,
        Some(root.join("kits").join("dlss").display().to_string())
    );
    assert_eq!(shown.driver.as_deref(), Some("612.03"));
    assert_eq!(shown.min_driver, "610.88");
    assert_eq!(shown.version, "310.9.16");
    assert!(shown.unavailable.is_none() && shown.blocked.is_none() && shown.present.is_empty());
    let amd = Pc {
        gpus: vec![Gpu {
            nvidia: false,
            name: "AMD Radeon RX 7800 XT".into(),
            driver: None,
        }],
        ..rtx50
    };
    let shown = view(&port, &amd, false, true, &record);
    assert_eq!(shown.package, None);
    assert_eq!(shown.download, 0);
    assert!(!shown.supported && shown.running);
    assert_eq!(
        shown.unavailable,
        Some(Unavailable::NoNvidia {
            card: Some("AMD Radeon RX 7800 XT".into())
        })
    );
    let json = serde_json::to_value(&shown).unwrap();
    assert_eq!(json["unavailable"]["reason"], "no_nvidia");
    assert_eq!(json["state"], "missing");
    let _ = fs::remove_dir_all(&root);
}

#[test]
#[ignore]
fn real_rtx_50_member_comes_by_ranges() {
    let root = scratch("real");
    let at = Place {
        dir: root.join("dlss"),
        shared: false,
        search: vec![root.clone()],
    };
    let say = |line: String| eprintln!("{line}");
    let watch = Watch {
        progress: &nothing,
        stopped: &never,
        say: &say,
    };
    let record = root.join("record.txt");
    let fetched = install(
        &Http { url: ARCHIVE.url },
        &ARCHIVE,
        &SIGNED,
        &at,
        &root.join("work"),
        &record,
        &watch,
    )
    .unwrap();
    let hash = file_sha256(&at.dir.join(DLL)).unwrap();
    eprintln!(
        "downloaded {} bytes of the {}-byte archive, whole archive: {}, SHA-256 {hash}, pinned: {}",
        fetched.bytes,
        ARCHIVE.size,
        fetched.whole,
        hash == SIGNED.sha256
    );
    assert!(!fetched.whole);
    assert_eq!(hash, SIGNED.sha256);
    assert_eq!(state(&at.dir, &SIGNED, &record), State::Installed);
    let _ = fs::remove_dir_all(&root);
}
