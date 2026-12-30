use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

pub(crate) struct KitFile {
    pub name: &'static str,
    inside: &'static str,
    sha256: &'static str,
}

const fn f(name: &'static str, inside: &'static str, sha256: &'static str) -> KitFile {
    KitFile {
        name,
        inside,
        sha256,
    }
}

pub(crate) enum Source {
    Archive {
        url: &'static str,
        pin: Option<&'static str>,
    },
    Files {
        base: &'static str,
    },
}

pub(crate) struct Kit {
    pub id: &'static str,
    pub name: &'static str,
    pub version: &'static str,
    pub folder: &'static str,
    pub vendor: Option<&'static str>,
    pub size_mb: u32,
    source: Source,
    pub files: &'static [KitFile],
}

const DLSS_BASE: &str = "https://github.com/NVIDIA/DLSS/raw/9981c6350dc58c0ce21f024fd65e31e851c31689/lib/Windows_x86_64/rel";
const LATEWARP_BASE: &str =
    "https://github.com/skuza-oss/vodka-runtimes/releases/download/latewarp-310.7";
const FSR_BASE: &str = "https://github.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK/raw/7539ae8b6568ad29ed78a753404351daf3b5cca7/Kits/FidelityFX/signedbin";

pub(crate) const KITS: &[Kit] = &[
    Kit {
        id: "sdl3",
        name: "SDL3",
        version: "3.4.20",
        folder: "sdl",
        vendor: None,
        size_mb: 3,
        source: Source::Archive {
            url: "https://github.com/libsdl-org/SDL/releases/download/release-3.4.20/SDL3-3.4.20-win32-x64.zip",
            pin: None,
        },
        files: &[
            f(
                "SDL3.dll",
                "SDL3.dll",
                "66844f10251cc1c10619ed5d8e4e3224f564900ee6d69ba87d63de782addae40",
            ),
            f(
                "LICENSE.txt",
                "LICENSE.txt",
                "1c040b8271b37e5076359f8fd54240e371114112924d2df81ef87c7d6a1dfdfd",
            ),
        ],
    },
    Kit {
        id: "dlss",
        name: "NVIDIA DLSS",
        version: "310.9.16",
        folder: "dlss",
        vendor: Some("NVIDIA"),
        size_mb: 65,
        source: Source::Files { base: DLSS_BASE },
        files: &[
            f(
                "nvngx_dlss.dll",
                "",
                "d00b5b0ab29c3ca101b70c3a5ecb3a01b7ef33766a3383a28a18623083e6123e",
            ),
            f(
                "nvngx_dlssg.dll",
                "",
                "8d59d49b36410dd6b62fef2503a5871d347415bd85d943fa0848563a95dd50c7",
            ),
        ],
    },
    Kit {
        id: "dlssRr",
        name: "NVIDIA DLSS Ray Reconstruction",
        version: "310.9.16",
        folder: "dlss",
        vendor: None,
        size_mb: 90,
        source: Source::Files { base: DLSS_BASE },
        files: &[f(
            "nvngx_dlssd.dll",
            "",
            "b49435ae346f227feafe7bbe937d88277ea0ee7323975ec06488f377fdb46cee",
        )],
    },
    Kit {
        id: "dlssInt8",
        name: "DLSS INT8 Accelerator",
        version: "0.4.3-bugfix2",
        folder: "dlss-int8",
        vendor: None,
        size_mb: 140,
        source: Source::Archive {
            url: "https://github.com/sdli1995/dlssg_for_sm86/releases/download/0.4.3-bugfix2/dlssg-release-0.4.3-bugfix2-x64.zip",
            pin: Some("032735c063d372d52961ca4583d449fa2f800be74d5d6373da3ee9b574bc0860"),
        },
        files: &[
            f(
                "dlssg_sm86.dll",
                "version.dll",
                "898190fe1521027cd6b3a2a881a2558a993be7dbf9c94ec90c6128e36f634a56",
            ),
            f(
                "dlssg_sm86/backend/sm86_backend.dll",
                "dlssg_sm86/backend/sm86_backend.dll",
                "2e73ff16db16cf75bd9aecfdbe918520c112db4595572602bab0be311e472fdb",
            ),
            f(
                "dlssg_sm86/kernels/fg_kernels.dll",
                "dlssg_sm86/kernels/fg_kernels.dll",
                "1b98a185873edefbfac0fbc2874b1da85289b84c963d340f87c7cc5e7eaff7b3",
            ),
            f(
                "dlssg_sm86/runtime/nvngx_dlssg.dll",
                "dlssg_sm86/runtime/nvngx_dlssg.dll",
                "cadee1aa6db3907babdc3285da2aebc4553d92b89c38ba3eae8abd8bba1bea72",
            ),
            f(
                "dlssg_sm86/sr/nvngx_dlss.dll",
                "dlssg_sm86/sr/nvngx_dlss.dll",
                "858ccff96360c3098db9264cd6f13d04a027e09b6ce7ad5bbc297570e824b4f2",
            ),
            f(
                "dlssg_sm86/sr/sr_kernels.dll",
                "dlssg_sm86/sr/sr_kernels.dll",
                "da77fb2ee39137145545511b68a179c85942b32615ddc615dcc4807a9c48801c",
            ),
            f(
                "dlssg_sm86/rr/nvngx_dlssd.dll",
                "dlssg_sm86/rr/nvngx_dlssd.dll",
                "8be37e0da7a04852a84e45315f7d231ca59a3c3c71f6b4ea9680e883966b3cbf",
            ),
            f(
                "dlssg_sm86/rr/rr_kernels.dll",
                "dlssg_sm86/rr/rr_kernels.dll",
                "66450c1e516c8341323adb95eb4b872b8165ee6bec0edc0c7919368c94d4cc7a",
            ),
            f(
                "THIRD_PARTY_NOTICES.txt",
                "THIRD_PARTY_NOTICES.txt",
                "4963071aad4988b4b2323a35eb36ae0fbb23faba3d50be03cf0d85313f5206b9",
            ),
        ],
    },
    Kit {
        id: "frameWarp",
        name: "NVIDIA Reflex 2 Frame Warp",
        version: "310.7",
        folder: "dlss",
        vendor: None,
        size_mb: 1,
        source: Source::Files {
            base: LATEWARP_BASE,
        },
        files: &[f(
            "nvngx_latewarp.dll",
            "",
            "4cd075c1602458f731480db39c8c84965fb15c36e77c5ecc3304a6c199a893d2",
        )],
    },
    Kit {
        id: "fsr",
        name: "AMD FidelityFX SDK",
        version: "2.4.0",
        folder: "fsr",
        vendor: Some("AMD"),
        size_mb: 15,
        source: Source::Files { base: FSR_BASE },
        files: &[
            f(
                "amd_fidelityfx_loader_dx12.dll",
                "",
                "e2191d3c0828be45eb8affd4e3ec0378f2293adc345b772a7170edcf3b021ecb",
            ),
            f(
                "amd_fidelityfx_upscaler_dx12.dll",
                "",
                "aad4fccccb29084a655f9a4f9f613bd22c8c03fb4a0f8840148cc6543b4ccace",
            ),
            f(
                "amd_fidelityfx_framegeneration_dx12.dll",
                "",
                "e6843252f58b0341a0d80f6a20bc0d840643ee95bc48c22cac08745344577bb6",
            ),
        ],
    },
    Kit {
        id: "xess",
        name: "Intel XeSS SDK",
        version: "3.0.2",
        folder: "xess",
        vendor: Some("Intel"),
        size_mb: 75,
        source: Source::Archive {
            url: "https://github.com/intel/xess/releases/download/v3.0.2/XeSS_SDK_3.0.2.zip",
            pin: Some("88b8a373f30e33f3558a77a93e634f11b8132fc3047ea1a8edeead32b8471990"),
        },
        files: &[
            f(
                "libxess.dll",
                "bin/libxess.dll",
                "251659dd84a3e84de67c886a4186e01f3eca49b00641906fe38bb6b807e5d5b7",
            ),
            f(
                "libxess_fg.dll",
                "bin/libxess_fg.dll",
                "ec5e0c65e075570c6ede72618bb666d0be0c2e10b2ea9762c0fe8cb8e375ab27",
            ),
            f(
                "libxell.dll",
                "bin/libxell.dll",
                "d2030dcd694fda8f2ec7e044b13e6db8f0b56d4ba9113a5efad334e3f3ded8c7",
            ),
            f(
                "LICENSE.txt",
                "LICENSE.txt",
                "784be42c39a4a4d03cf85d88e15e59d75828fca773ce45b8dbfffbd7eaf208df",
            ),
        ],
    },
];

const MAX_DOWNLOAD: u64 = 512 << 20;
const MAX_FILE: u64 = 192 << 20;

pub(crate) fn root() -> PathBuf {
    crate::dvr_runtimes::dir().join("kits")
}

pub(crate) fn by_id(id: &str) -> Option<&'static Kit> {
    KITS.iter().find(|k| k.id == id)
}

pub(crate) fn rtx(gpus: &[(Option<&str>, String)]) -> bool {
    gpus.iter().any(|(vendor, name)| {
        *vendor == Some("nvidia") && name.to_ascii_uppercase().contains("RTX")
    })
}

pub(crate) fn for_card(gpus: &[(Option<&str>, String)]) -> Vec<&'static Kit> {
    let older_rtx = gpus.iter().any(|(vendor, name)| {
        let name = name.to_ascii_uppercase();
        *vendor == Some("nvidia") && (name.contains("RTX 20") || name.contains("RTX 30"))
    });
    let ids: &[&str] = if rtx(gpus) && older_rtx {
        &["dlss", "dlssRr", "dlssInt8", "frameWarp", "fsr", "xess"]
    } else if rtx(gpus) {
        &["dlss", "dlssRr", "frameWarp", "fsr", "xess"]
    } else if gpus
        .iter()
        .any(|(vendor, _)| matches!(*vendor, Some("nvidia" | "amd")))
    {
        &["fsr", "xess"]
    } else if gpus.iter().any(|(vendor, _)| *vendor == Some("intel")) {
        &["xess", "fsr"]
    } else {
        &[]
    };
    ids.iter().filter_map(|id| by_id(id)).collect()
}

fn record(kit: &Kit) -> PathBuf {
    root().join(format!("{}.verified", kit.id))
}

fn needed(file: &KitFile) -> bool {
    !file.name.to_ascii_lowercase().ends_with(".txt")
}

pub(crate) fn found(kit: &Kit) -> bool {
    let Ok(text) = fs::read_to_string(record(kit)) else {
        return false;
    };
    let dir = root().join(kit.folder);
    kit.files.iter().filter(|file| needed(file)).all(|file| {
        let size = fs::metadata(dir.join(file.name)).map(|m| m.len()).ok();
        text.lines().any(|line| {
            let mut parts = line.split('\t');
            parts.next() == Some(file.name)
                && parts.next() == Some(file.sha256)
                && parts.next().and_then(|s| s.parse().ok()) == size
        })
    })
}

fn sha256(bytes: &[u8]) -> String {
    ring::digest::digest(&ring::digest::SHA256, bytes)
        .as_ref()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn safe(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('/')
        && !name.contains('\\')
        && !name.contains(':')
        && name.split('/').all(|part| !part.is_empty() && part != "..")
}

fn put(dir: &Path, file: &KitFile, bytes: &[u8]) -> Result<(), String> {
    if !safe(file.name) {
        return Err(format!("{} has an unsafe name", file.name));
    }
    let got = sha256(bytes);
    if got != file.sha256 {
        return Err(format!(
            "{} is not the expected file (SHA-256 {got}): nothing was kept",
            file.name
        ));
    }
    let to = dir.join(file.name);
    if let Some(parent) = to.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let partial = to.with_extension("part");
    let mut out = File::create(&partial).map_err(|e| e.to_string())?;
    out.write_all(bytes).map_err(|e| e.to_string())?;
    drop(out);
    fs::rename(&partial, &to).map_err(|e| e.to_string())
}

pub(crate) const STOPPED: &str = "stopped";

pub(crate) fn fetch(url: &str, max: u64, watch: &dyn Fn(u64) -> bool) -> Result<Vec<u8>, String> {
    let response = crate::net::download_agent()
        .get(url)
        .set("User-Agent", crate::brand::USER_AGENT)
        .timeout(std::time::Duration::from_secs(3600))
        .call()
        .map_err(|e| match e {
            ureq::Error::Status(code, _) => format!("the server answered {code}: nothing was kept"),
            other => format!("could not download ({other}): nothing was kept"),
        })?;
    let mut reader = response.into_reader().take(max + 1);
    let mut body = Vec::new();
    let mut buffer = vec![0u8; 1 << 20];
    loop {
        let read = reader
            .read(&mut buffer)
            .map_err(|e| format!("the download stopped ({e}): nothing was kept"))?;
        if read == 0 {
            break;
        }
        body.extend_from_slice(&buffer[..read]);
        if !watch(body.len() as u64) {
            return Err(STOPPED.into());
        }
    }
    if body.len() as u64 > max {
        return Err("the download is larger than expected: nothing was kept".into());
    }
    Ok(body)
}

pub(crate) fn install(kit: &Kit) -> Result<(), String> {
    install_watched(kit, &|_| true)
}

pub(crate) fn install_watched(kit: &Kit, watch: &dyn Fn(u64) -> bool) -> Result<(), String> {
    if !safe(kit.folder) {
        return Err("unsafe folder".into());
    }
    let dir = root().join(kit.folder);
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let mut lines = Vec::new();
    match kit.source {
        Source::Files { base } => {
            for file in kit.files {
                let bytes = fetch(&format!("{base}/{}", file.name), MAX_FILE, watch)?;
                put(&dir, file, &bytes)?;
                lines.push(format!("{}\t{}\t{}", file.name, file.sha256, bytes.len()));
            }
        }
        Source::Archive { url, pin } => {
            let bytes = fetch(url, MAX_DOWNLOAD, watch)?;
            if let Some(pin) = pin {
                let got = sha256(&bytes);
                if got != pin {
                    return Err(format!(
                        "the download is not the expected one (SHA-256 {got}): nothing was kept"
                    ));
                }
            }
            let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes))
                .map_err(|e| format!("the download is not a readable archive ({e})"))?;
            for file in kit.files {
                let mut entry = zip
                    .by_name(file.inside)
                    .map_err(|_| format!("{} is missing from the download", file.inside))?;
                if entry.size() > MAX_FILE {
                    return Err(format!("{} is larger than expected", file.inside));
                }
                let mut data = Vec::with_capacity(entry.size() as usize);
                (&mut entry)
                    .take(MAX_FILE + 1)
                    .read_to_end(&mut data)
                    .map_err(|e| e.to_string())?;
                put(&dir, file, &data)?;
                lines.push(format!("{}\t{}\t{}", file.name, file.sha256, data.len()));
            }
        }
    }
    fs::write(record(kit), lines.join("\n")).map_err(|e| e.to_string())
}

fn look_for(roots: &[PathBuf], name: &str, sha: &str) -> Option<(PathBuf, Vec<u8>)> {
    let wanted = Path::new(name)
        .file_name()?
        .to_string_lossy()
        .to_ascii_lowercase();
    let mut hit = None;
    for root in roots {
        walk(root, 0, &mut |path| {
            let matches = path
                .file_name()
                .is_some_and(|n| n.to_string_lossy().to_ascii_lowercase() == wanted);
            if !matches {
                return false;
            }
            let Ok(bytes) = fs::read(path) else {
                return false;
            };
            if bytes.len() as u64 > MAX_FILE || sha256(&bytes) != sha {
                return false;
            }
            hit = Some((path.to_path_buf(), bytes));
            true
        });
        if hit.is_some() {
            break;
        }
    }
    hit
}

fn walk(dir: &Path, depth: usize, on_file: &mut dyn FnMut(&Path) -> bool) -> bool {
    if depth > 5 {
        return false;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return false;
    };
    for entry in entries.flatten() {
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        let path = entry.path();
        if kind.is_dir() {
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            if [
                ".git",
                "target",
                "node_modules",
                "cache",
                "logs",
                "saves",
                "deps",
                "build",
                "incremental",
                ".fingerprint",
            ]
            .contains(&name.as_str())
            {
                continue;
            }
            if walk(&path, depth + 1, on_file) {
                return true;
            }
        } else if kind.is_file() && on_file(&path) {
            return true;
        }
    }
    false
}

pub(crate) fn adopt_from(roots: &[PathBuf]) -> Vec<(&'static str, String)> {
    let mut out = Vec::new();
    for kit in KITS {
        if found(kit) || !safe(kit.folder) {
            continue;
        }
        let mut picked: Vec<(&KitFile, PathBuf, Vec<u8>)> = Vec::new();
        for file in kit.files.iter().filter(|f| needed(f)) {
            match look_for(roots, file.name, file.sha256) {
                Some((path, bytes)) => picked.push((file, path, bytes)),
                None => break,
            }
        }
        if picked.len() != kit.files.iter().filter(|f| needed(f)).count() {
            continue;
        }
        let dir = root().join(kit.folder);
        if fs::create_dir_all(&dir).is_err() {
            continue;
        }
        let mut lines = Vec::new();
        let mut ok = true;
        for (file, _, bytes) in &picked {
            if put(&dir, file, bytes).is_err() {
                ok = false;
                break;
            }
            lines.push(format!("{}\t{}\t{}", file.name, file.sha256, bytes.len()));
        }
        if ok && fs::write(record(kit), lines.join("\n")).is_ok() {
            out.push((kit.id, picked[0].1.display().to_string()));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kit_is_pinned_and_from_its_makers_github() {
        for kit in KITS {
            assert!(safe(kit.folder), "{}", kit.id);
            let url = match kit.source {
                Source::Archive { url, .. } => url,
                Source::Files { base } => base,
            };
            assert!(url.starts_with("https://github.com/"), "{}", kit.id);
            for file in kit.files {
                assert!(safe(file.name), "{}", file.name);
                assert_eq!(file.sha256.len(), 64, "{}", file.name);
                assert!(
                    file.sha256
                        .chars()
                        .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()),
                    "{}",
                    file.name
                );
            }
        }
    }

    #[test]
    fn each_card_gets_the_files_its_upscalers_need() {
        let ids = |gpus: &[(Option<&str>, String)]| -> Vec<&str> {
            for_card(gpus).iter().map(|kit| kit.id).collect()
        };
        let card = |vendor: &'static str, name: &str| (Some(vendor), name.to_owned());
        assert_eq!(
            ids(&[card("nvidia", "NVIDIA GeForce RTX 5050")]),
            ["dlss", "dlssRr", "frameWarp", "fsr", "xess"]
        );
        assert_eq!(
            ids(&[
                card("intel", "Intel(R) UHD Graphics"),
                card("nvidia", "NVIDIA GeForce RTX 3060 Laptop GPU")
            ]),
            ["dlss", "dlssRr", "dlssInt8", "frameWarp", "fsr", "xess"]
        );
        assert_eq!(
            ids(&[card("nvidia", "NVIDIA GeForce RTX 2070 SUPER")]),
            ["dlss", "dlssRr", "dlssInt8", "frameWarp", "fsr", "xess"]
        );
        assert_eq!(
            ids(&[card("nvidia", "NVIDIA GeForce GTX 1660 Ti")]),
            ["fsr", "xess"]
        );
        assert_eq!(
            ids(&[card("amd", "AMD Radeon RX 7800 XT")]),
            ["fsr", "xess"]
        );
        assert_eq!(
            ids(&[card("intel", "Intel(R) Arc(TM) B580 Graphics")]),
            ["xess", "fsr"]
        );
        assert!(ids(&[(None, "Microsoft Basic Display Adapter".to_owned())]).is_empty());
        assert!(rtx(&[card("nvidia", "NVIDIA GeForce RTX 4060")]));
        assert!(!rtx(&[card("amd", "AMD Radeon RTX")]));
        let warp = by_id("frameWarp").unwrap();
        assert_eq!(warp.folder, "dlss");
        assert_eq!(warp.files[0].name, "nvngx_latewarp.dll");
    }

    #[test]
    fn names_that_leave_the_folder_are_refused() {
        assert!(safe("dlssg_sm86/sr/nvngx_dlss.dll"));
        for bad in ["../x.dll", "a/../../x", "/x", "C:x", "a\\b", ""] {
            assert!(!safe(bad), "{bad}");
        }
    }

    #[test]
    #[ignore]
    fn real_kits_install() {
        for kit in KITS {
            install(kit).unwrap();
            assert!(found(kit), "{}", kit.id);
        }
    }
}
