use serde::Serialize;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[derive(Serialize, Debug)]
pub(crate) struct Dep {
    pub id: &'static str,
    pub name: &'static str,
    pub found: bool,
    pub detail: Option<String>,
    pub required: bool,
}

#[derive(Serialize, Debug)]
pub(crate) struct Library {
    pub name: String,
    pub path: Option<String>,
}

#[derive(Serialize, Debug)]
pub(crate) struct Report {
    pub system: &'static str,
    pub deps: Vec<Dep>,
    pub program: Option<String>,
    pub program_kind: Option<&'static str>,
    pub libraries: Vec<Library>,
    pub notes: Vec<String>,
}

fn first_line(program: &str, args: &[&str]) -> Option<String> {
    let mut c = Command::new(program);
    c.args(args).stdin(Stdio::null()).stderr(Stdio::null());
    crate::platform::configure_background_command(&mut c);
    let out = c.output().ok().filter(|o| o.status.success())?;
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .map(str::to_string)
}

fn output_of(program: &str, args: &[&str]) -> Option<String> {
    let mut c = Command::new(program);
    c.args(args).stdin(Stdio::null()).stderr(Stdio::null());
    crate::platform::configure_background_command(&mut c);
    let out = c.output().ok()?;
    Some(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn dep(
    id: &'static str,
    name: &'static str,
    found: bool,
    detail: Option<String>,
    required: bool,
) -> Dep {
    Dep {
        id,
        name,
        found,
        detail,
        required,
    }
}

fn plist_string(text: &str, key: &str) -> Option<String> {
    let at = text.find(&format!("<key>{key}</key>"))?;
    let rest = &text[at..];
    let start = rest.find("<string>")? + "<string>".len();
    let end = rest[start..].find("</string>")?;
    Some(rest[start..start + end].trim().to_string())
}

fn ldconfig_has(cache: &str, stem: &str) -> Option<String> {
    cache
        .lines()
        .map(str::trim)
        .find(|l| l.starts_with(stem))
        .and_then(|l| l.split("=>").nth(1))
        .map(|p| p.trim().to_string())
}

fn vulkan_icds() -> Vec<String> {
    let mut dirs: Vec<PathBuf> = vec!["/usr/share/vulkan/icd.d".into(), "/etc/vulkan/icd.d".into()];
    if let Some(data) = std::env::var_os("XDG_DATA_DIRS") {
        dirs.extend(std::env::split_paths(&data).map(|d| d.join("vulkan/icd.d")));
    }
    if let Some(home) = std::env::var_os("HOME") {
        dirs.push(Path::new(&home).join(".local/share/vulkan/icd.d"));
    }
    let mut out: Vec<String> = dirs
        .iter()
        .filter_map(|d| std::fs::read_dir(d).ok())
        .flatten()
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|n| n.ends_with(".json"))
        .collect();
    out.sort();
    out.dedup();
    out
}

fn macos_deps(notes: &mut Vec<String>) -> Vec<Dep> {
    let mut deps = Vec::new();
    deps.push(dep(
        "macos",
        "macOS",
        true,
        first_line("sw_vers", &["-productVersion"]),
        true,
    ));
    let arm = first_line("sysctl", &["-n", "hw.optional.arm64"]).as_deref() == Some("1");
    if arm {
        let rosetta = Command::new("/usr/bin/arch")
            .args(["-x86_64", "/usr/bin/true"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success());
        deps.push(dep("rosetta", "Rosetta 2", rosetta, None, true));
        if !rosetta {
            notes.push("Windows builds run through an x86-64 Wine: install Rosetta with `softwareupdate --install-rosetta --agree-to-license`.".into());
        }
    }
    let crossover = crate::runner::crossover_wine();
    let app = crossover.as_deref().and_then(|wine| {
        wine.ancestors()
            .find(|p| p.extension().is_some_and(|e| e == "app"))
            .map(Path::to_path_buf)
    });
    let version = app
        .as_ref()
        .and_then(|a| std::fs::read_to_string(a.join("Contents/Info.plist")).ok())
        .and_then(|t| plist_string(&t, "CFBundleShortVersionString"));
    deps.push(dep(
        "crossover",
        "CrossOver",
        crossover.is_some(),
        version,
        false,
    ));
    let bottles = crate::runner::bottles();
    deps.push(dep(
        "bottles",
        "CrossOver bottles",
        !bottles.is_empty(),
        (!bottles.is_empty()).then(|| bottles.join(", ")),
        false,
    ));
    let wine = crate::runner::found_wine();
    deps.push(dep(
        "wine",
        "Wine / Game Porting Toolkit",
        wine.is_some(),
        wine.as_ref().map(|p| p.display().to_string()),
        false,
    ));
    let support = app
        .as_ref()
        .map(|a| a.join("Contents/SharedSupport/CrossOver"));
    let d3dmetal = support
        .as_ref()
        .map(|s| s.join("lib64/apple_gptk/external/D3DMetal.framework"))
        .filter(|p| p.exists());
    deps.push(dep("d3dmetal", "D3DMetal", d3dmetal.is_some(), None, false));
    let moltenvk = [
        support.as_ref().map(|s| s.join("lib64/libMoltenVK.dylib")),
        Some(PathBuf::from("/opt/homebrew/lib/libMoltenVK.dylib")),
        Some(PathBuf::from("/usr/local/lib/libMoltenVK.dylib")),
    ]
    .into_iter()
    .flatten()
    .find(|p| p.is_file());
    deps.push(dep("moltenvk", "MoltenVK", moltenvk.is_some(), None, false));
    deps.push(dep(
        "metalfx",
        "MetalFX (Streamline files)",
        crate::runner::metalfx_dir().is_some(),
        None,
        false,
    ));
    let runner = crate::runner::current();
    deps.push(dep(
        "runner",
        "Runner in use",
        runner.is_some(),
        runner.map(|r| r.describe()),
        true,
    ));
    if crossover.is_none() && wine.is_none() {
        notes.push("No runner found: Windows builds need CrossOver or Wine / Game Porting Toolkit on a Mac (Settings › Game and tools).".into());
    }
    deps
}

fn linux_deps(notes: &mut Vec<String>) -> Vec<Dep> {
    let mut deps = Vec::new();
    deps.push(dep(
        "glibc",
        "glibc",
        true,
        first_line("getconf", &["GNU_LIBC_VERSION"]),
        true,
    ));
    let cache = output_of("ldconfig", &["-p"])
        .or_else(|| output_of("/sbin/ldconfig", &["-p"]))
        .unwrap_or_default();
    let loader = ldconfig_has(&cache, "libvulkan.so.1");
    deps.push(dep(
        "vulkan",
        "Vulkan loader (libvulkan.so.1)",
        loader.is_some(),
        loader.clone(),
        true,
    ));
    let icds = vulkan_icds();
    deps.push(dep(
        "vulkan_icd",
        "Vulkan drivers (ICDs)",
        !icds.is_empty(),
        (!icds.is_empty()).then(|| icds.join(", ")),
        true,
    ));
    let gpus = output_of("vulkaninfo", &["--summary"]).map(|t| {
        t.lines()
            .filter_map(|l| {
                l.trim()
                    .strip_prefix("deviceName")
                    .map(|r| r.trim_start_matches([' ', '=']).trim().to_string())
            })
            .collect::<Vec<_>>()
            .join(", ")
    });
    deps.push(dep(
        "vulkaninfo",
        "vulkaninfo (vulkan-tools)",
        gpus.is_some(),
        gpus.filter(|g| !g.is_empty()),
        false,
    ));
    let webkit = ldconfig_has(&cache, "libwebkit2gtk-4.1.so");
    let appimage = std::env::var_os("APPIMAGE").is_some();
    deps.push(dep(
        "webkit",
        "WebKitGTK 4.1",
        webkit.is_some() || appimage,
        if appimage {
            Some("bundled in the AppImage".into())
        } else {
            webkit
        },
        true,
    ));
    let wine = first_line("wine", &["--version"]);
    deps.push(dep("wine", "Wine", wine.is_some(), wine, false));
    notes.push("On Linux the launcher runs native builds only: it does not start Windows programs through Wine or Proton.".into());
    if loader.is_none() || icds.is_empty() {
        notes.push("Install the Vulkan loader and your GPU's Vulkan driver: on Debian and Ubuntu `sudo apt install libvulkan1 mesa-vulkan-drivers vulkan-tools`, on Fedora `sudo dnf install vulkan-loader mesa-vulkan-drivers vulkan-tools`, on Arch `sudo pacman -S vulkan-icd-loader vulkan-tools` and your driver.".into());
    }
    deps
}

fn windows_deps() -> Vec<Dep> {
    let system = std::env::var_os("SystemRoot")
        .map(|r| Path::new(&r).join("System32"))
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows\System32"));
    let has = |dll: &str| system.join(dll).is_file();
    vec![
        dep(
            "d3d12",
            "Direct3D 12 (d3d12.dll)",
            has("d3d12.dll"),
            None,
            true,
        ),
        dep("dxgi", "DXGI (dxgi.dll)", has("dxgi.dll"), None, true),
        dep(
            "vcruntime",
            "Visual C++ runtime (vcruntime140.dll)",
            has("vcruntime140.dll"),
            None,
            true,
        ),
        dep(
            "vulkan",
            "Vulkan loader (vulkan-1.dll)",
            has("vulkan-1.dll"),
            None,
            false,
        ),
    ]
}

fn libraries(program: &Path) -> Vec<Library> {
    let path = program.display().to_string();
    if cfg!(target_os = "macos") {
        let text = output_of("otool", &["-L", &path]).unwrap_or_default();
        text.lines()
            .skip(1)
            .filter_map(|l| l.trim().split(" (").next().map(str::to_string))
            .filter(|n| !n.is_empty())
            .map(|name| {
                let found = !name.starts_with('/')
                    || Path::new(&name).exists()
                    || name.starts_with("/System/")
                    || name.starts_with("/usr/lib/");
                Library {
                    path: found.then(|| name.clone()),
                    name,
                }
            })
            .collect()
    } else if cfg!(windows) {
        Vec::new()
    } else {
        let text = output_of("ldd", &[&path]).unwrap_or_default();
        parse_ldd(&text)
    }
}

fn parse_ldd(text: &str) -> Vec<Library> {
    text.lines()
        .filter_map(|l| {
            let l = l.trim();
            let (name, rest) = l
                .split_once("=>")
                .map_or((l, ""), |(a, b)| (a.trim(), b.trim()));
            let name = name.split(" (").next()?.trim().to_string();
            if name.is_empty() || name.starts_with("linux-vdso") {
                return None;
            }
            let path = if rest.starts_with("not found") {
                None
            } else {
                Some(rest.split(" (").next().unwrap_or(&name).trim().to_string())
                    .filter(|p| !p.is_empty())
                    .or(Some(name.clone()))
            };
            Some(Library { name, path })
        })
        .collect()
}

pub(crate) fn report(program: Option<&Path>) -> Report {
    let mut notes = Vec::new();
    let (system, deps) = if cfg!(target_os = "macos") {
        ("macos", macos_deps(&mut notes))
    } else if cfg!(windows) {
        ("windows", windows_deps())
    } else {
        ("linux", linux_deps(&mut notes))
    };
    let program = program.filter(|p| p.is_file());
    let windows_program = program.is_some_and(|p| {
        matches!(
            crate::platform::binary_kind(p),
            crate::platform::Binary::Windows
        )
    });
    let libraries = match program {
        Some(p) if !windows_program => libraries(p),
        _ => Vec::new(),
    };
    if windows_program && !cfg!(windows) {
        notes.push("The build is a Windows program: it runs through the runner, so its libraries are the runner's.".into());
    }
    let missing = libraries.iter().filter(|l| l.path.is_none()).count();
    if missing > 0 {
        notes.push(format!(
            "{missing} librar{} the program links cannot be found.",
            if missing == 1 { "y" } else { "ies" }
        ));
    }
    Report {
        system,
        deps,
        program: program.map(|p| p.display().to_string()),
        program_kind: program.map(|_| if windows_program { "windows" } else { "native" }),
        libraries,
        notes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ldd_output_marks_what_is_missing() {
        let text = "\tlinux-vdso.so.1 (0x00007ffd)\n\tlibvulkan.so.1 => not found\n\tlibc.so.6 => /lib/x86_64-linux-gnu/libc.so.6 (0x00007f)\n\t/lib64/ld-linux-x86-64.so.2 (0x00007f)\n";
        let libs = parse_ldd(text);
        assert_eq!(libs.len(), 3);
        assert_eq!(libs[0].name, "libvulkan.so.1");
        assert!(libs[0].path.is_none());
        assert_eq!(
            libs[1].path.as_deref(),
            Some("/lib/x86_64-linux-gnu/libc.so.6")
        );
        assert!(libs[2].path.is_some());
    }

    #[test]
    fn plist_versions_are_read() {
        let text = "<dict><key>CFBundleShortVersionString</key>\n<string>25.1.0</string></dict>";
        assert_eq!(
            plist_string(text, "CFBundleShortVersionString").as_deref(),
            Some("25.1.0")
        );
    }

    #[test]
    fn ldconfig_lines_resolve() {
        let cache = "\tlibvulkan.so.1 (libc6,x86-64) => /usr/lib/x86_64-linux-gnu/libvulkan.so.1\n";
        assert_eq!(
            ldconfig_has(cache, "libvulkan.so.1").as_deref(),
            Some("/usr/lib/x86_64-linux-gnu/libvulkan.so.1")
        );
        assert!(ldconfig_has(cache, "libwebkit").is_none());
    }
}
