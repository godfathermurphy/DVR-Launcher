use crate::notify::Ctx;
use serde::Serialize;
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::Duration;

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Debug)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Need {
    Required,
    Optional,
}

#[derive(Clone, Serialize, Debug)]
#[serde(tag = "state", rename_all = "snake_case")]
pub(crate) enum Install {
    Running,
    Done,
    Failed { error: String },
}

#[derive(Serialize, Debug)]
pub(crate) struct RuntimeView {
    pub id: &'static str,
    pub name: &'static str,
    pub vendor: Option<&'static str>,
    pub kit: bool,
    pub found: bool,
    pub detail: Option<String>,
    pub need: Need,
    pub installable: bool,
    pub size_mb: u32,
    pub install: Option<Install>,
}

#[derive(Serialize, Debug)]
pub(crate) struct Report {
    pub windows_build: u32,
    pub runtimes: Vec<RuntimeView>,
}

static INSTALLS: Mutex<BTreeMap<&'static str, Install>> = Mutex::new(BTreeMap::new());

const VCREDIST_URL: &str = "https://aka.ms/vs/17/release/vc_redist.x64.exe";
const VCREDIST_WINGET: &str = "Microsoft.VCRedist.2015+.x64";
const DOTNET_WINGET: &str = "Microsoft.DotNet.DesktopRuntime.8";
const DIRECTX_WINGET: &str = "Microsoft.DirectX";
const DIRECTX_URL: &str = "https://download.microsoft.com/download/8/4/A/84A35BF1-DAFE-4AE8-82AF-AD2AE20B6B14/directx_Jun2010_redist.exe";
const DIRECTX_MAX: u64 = 128 << 20;
const DIRECTX_FILES: [&str; 2] = ["d3dx9_43.dll", "xinput1_3.dll"];

pub(crate) type Log = std::sync::Arc<dyn Fn(String) + Send + Sync>;

const AGILITY_VERSION: &str = "1.620.2";
const AGILITY_SHA256: &str = "70489669c2bbeaf318b62d72b0ac3e753d521387bfc848c9763791c4e920bfcc";
const AGILITY_MAX: u64 = 64 << 20;
const AGILITY_DLLS: [&str; 2] = ["D3D12Core.dll", "d3d12SDKLayers.dll"];

fn agility_url() -> String {
    format!(
        "https://api.nuget.org/v3-flatcontainer/microsoft.direct3d.d3d12/{AGILITY_VERSION}/microsoft.direct3d.d3d12.{AGILITY_VERSION}.nupkg"
    )
}

pub(crate) fn dir() -> PathBuf {
    crate::launcher::workspace().join("runtimes")
}

fn agility_dir() -> PathBuf {
    dir().join("agility").join("D3D12")
}

fn system32() -> PathBuf {
    std::env::var_os("SystemRoot")
        .map(|r| Path::new(&r).join("System32"))
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows\System32"))
}

fn program_files() -> PathBuf {
    std::env::var_os("ProgramFiles")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Program Files"))
}

#[cfg(windows)]
pub(crate) fn windows_build() -> u32 {
    static BUILD: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *BUILD.get_or_init(|| {
        reg_value(
            r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion",
            "CurrentBuildNumber",
        )
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(0)
    })
}

#[cfg(windows)]
pub(crate) fn hags_on() -> Option<bool> {
    match reg_value(
        r"HKLM\SYSTEM\CurrentControlSet\Control\GraphicsDrivers",
        "HwSchMode",
    )?
    .as_str()
    {
        "0x2" => Some(true),
        "0x1" => Some(false),
        _ => None,
    }
}

#[cfg(not(windows))]
pub(crate) fn hags_on() -> Option<bool> {
    None
}

#[cfg(not(windows))]
pub(crate) fn windows_build() -> u32 {
    0
}

#[cfg(windows)]
fn reg_value(key: &str, name: &str) -> Option<String> {
    let mut c = Command::new(system32().join("reg.exe"));
    c.args(["query", key, "/v", name])
        .stdin(Stdio::null())
        .stderr(Stdio::null());
    crate::platform::configure_background_command(&mut c);
    let out = c.output().ok().filter(|o| o.status.success())?;
    parse_reg_value(&String::from_utf8_lossy(&out.stdout), name)
}

#[cfg(any(windows, test))]
fn parse_reg_value(text: &str, name: &str) -> Option<String> {
    text.lines().find_map(|line| {
        let line = line.trim();
        let rest = line.strip_prefix(name)?.trim_start();
        let (kind, value) = rest.split_once(char::is_whitespace)?;
        kind.starts_with("REG_").then(|| value.trim().to_string())
    })
}

#[cfg(windows)]
fn vcredist() -> (bool, Option<String>) {
    let key = r"HKLM\SOFTWARE\Microsoft\VisualStudio\14.0\VC\Runtimes\X64";
    let installed = reg_value(key, "Installed").is_some_and(|v| v == "0x1");
    let version = reg_value(key, "Version");
    if installed {
        return (true, version);
    }
    let s = system32();
    let dlls = ["vcruntime140.dll", "vcruntime140_1.dll", "msvcp140.dll"]
        .iter()
        .all(|d| s.join(d).is_file());
    (dlls, None)
}

#[cfg(not(windows))]
fn vcredist() -> (bool, Option<String>) {
    (false, None)
}

fn dotnet8() -> (bool, Option<String>) {
    let root = program_files().join(r"dotnet\shared\Microsoft.WindowsDesktop.App");
    let mut versions: Vec<String> = fs::read_dir(root)
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|n| n.starts_with("8."))
        .collect();
    versions.sort();
    let newest = versions.pop();
    (newest.is_some(), newest)
}

fn directx9() -> bool {
    let windows = system32()
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_default();
    directx9_in(&windows)
}

fn directx9_in(windows: &Path) -> bool {
    let wow = windows.join("SysWOW64");
    let mut folders = vec![windows.join("System32")];
    if wow.is_dir() {
        folders.push(wow);
    }
    folders
        .iter()
        .all(|folder| DIRECTX_FILES.iter().all(|file| folder.join(file).is_file()))
}

fn agility() -> bool {
    let d = agility_dir();
    AGILITY_DLLS.iter().all(|f| d.join(f).is_file())
}

pub(crate) fn report() -> Report {
    if !cfg!(windows) {
        return Report {
            windows_build: 0,
            runtimes: Vec::new(),
        };
    }
    let build = windows_build();
    let installs = INSTALLS.lock().unwrap().clone();
    let state = |id: &str| {
        installs.get(id).cloned().map(|install| match install {
            Install::Failed { error } => Install::Failed {
                error: crate::i18n::localize(&error),
            },
            other => other,
        })
    };
    let s = system32();
    let (vc, vc_version) = vcredist();
    let (net, net_version) = dotnet8();
    let win10 = build > 0 && build < 22000;
    let mut runtimes = vec![
        RuntimeView {
            id: "d3d12",
            name: "Direct3D 12",
            found: s.join("d3d12.dll").is_file() && s.join("dxgi.dll").is_file(),
            detail: (build > 0).then(|| format!("Windows build {build}")),
            need: Need::Required,
            installable: false,
            size_mb: 0,
            install: None,
            vendor: None,
            kit: false,
        },
        RuntimeView {
            id: "vcredist",
            name: "Microsoft Visual C++ 2015-2022 (x64)",
            found: vc,
            detail: vc_version,
            need: Need::Required,
            installable: cfg!(windows),
            size_mb: 25,
            install: state("vcredist"),
            vendor: None,
            kit: false,
        },
        RuntimeView {
            id: "agility",
            name: "Direct3D 12 Agility SDK",
            found: agility(),
            detail: Some(AGILITY_VERSION.to_string()),
            need: if win10 {
                Need::Required
            } else {
                Need::Optional
            },
            installable: true,
            size_mb: 20,
            install: state("agility"),
            vendor: None,
            kit: false,
        },
        RuntimeView {
            id: "dotnet8",
            name: ".NET 8 Desktop Runtime",
            found: net,
            detail: net_version,
            need: Need::Optional,
            installable: cfg!(windows),
            size_mb: 55,
            install: state("dotnet8"),
            vendor: None,
            kit: false,
        },
        RuntimeView {
            id: "directx9",
            name: "DirectX End-User Runtime (June 2010)",
            found: directx9(),
            detail: None,
            need: Need::Optional,
            installable: cfg!(windows),
            size_mb: 95,
            install: state("directx9"),
            vendor: None,
            kit: false,
        },
    ];
    runtimes.extend(crate::dvr_kits::KITS.iter().map(|kit| RuntimeView {
        id: kit.id,
        name: kit.name,
        vendor: kit.vendor,
        kit: true,
        found: crate::dvr_kits::found(kit),
        detail: Some(kit.version.to_string()),
        need: Need::Optional,
        installable: true,
        size_mb: kit.size_mb,
        install: state(kit.id),
    }));
    Report {
        windows_build: build,
        runtimes,
    }
}

pub(crate) fn start_install(
    id: &str,
    ports: Vec<PathBuf>,
    ctx: &Ctx,
    log: Log,
) -> Result<(), String> {
    let id: &'static str = match id {
        "vcredist" => "vcredist",
        "agility" => "agility",
        "dotnet8" => "dotnet8",
        "directx9" => "directx9",
        other => match crate::dvr_kits::by_id(other) {
            Some(kit) => kit.id,
            None => return Err(format!("Unknown runtime: {other}")),
        },
    };
    {
        let mut installs = INSTALLS.lock().unwrap();
        if matches!(installs.get(id), Some(Install::Running)) {
            return Ok(());
        }
        installs.insert(id, Install::Running);
    }
    ctx.request_repaint();
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let result = match id {
            "vcredist" => install_vcredist(&log),
            "agility" => install_agility(&ports),
            "dotnet8" => winget(DOTNET_WINGET, false, &log)
                .map_err(|(_, error)| error)
                .and_then(|_| {
                    dotnet8()
                        .0
                        .then_some(())
                        .ok_or_else(|| "installed, but not found afterwards".to_string())
                }),
            "directx9" => install_directx9(&log),
            kit => match crate::dvr_kits::by_id(kit) {
                Some(kit) => crate::dvr_kits::install(kit),
                None => Err("Unknown runtime".into()),
            },
        };
        let state = match result {
            Ok(()) => Install::Done,
            Err(error) => {
                let error = crate::report::scrub(&error, &[]);
                log(format!("Installing {id} failed: {error}"));
                Install::Failed { error }
            }
        };
        INSTALLS.lock().unwrap().insert(id, state);
        ctx.request_repaint();
    });
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Winget {
    Installed,
    AlreadyThere,
}

type WingetError = (crate::tools::WingetOutcome, String);

fn winget(package: &str, force: bool, log: &Log) -> Result<Winget, WingetError> {
    let mut c = Command::new("winget");
    c.args([
        "install",
        "--id",
        package,
        "--exact",
        "--source",
        "winget",
        "--silent",
        "--accept-package-agreements",
        "--accept-source-agreements",
    ])
    .stdin(Stdio::null());
    if force {
        c.arg("--force");
    }
    crate::platform::configure_background_command(&mut c);
    let out = c.output().map_err(|e| {
        log(format!("winget could not start for {package}: {e}"));
        (
            crate::tools::WingetOutcome::Failed,
            msg!("winget, Windows' package installer, could not start. Update App Installer from the Microsoft Store, then try again."),
        )
    })?;
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let tail: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| l.len() > 1 && l.chars().any(char::is_alphanumeric))
        .collect();
    let tail = tail[tail.len().saturating_sub(3)..].join(" | ");
    let code = out.status.code();
    log(format!(
        "winget install {package}{} ended with exit code {}: {tail}",
        if force { " --force" } else { "" },
        code.map_or("none".to_owned(), |code| format!(
            "{code} ({:#010X})",
            code as u32
        ))
    ));
    winget_result(code, &tail)
}

fn winget_result(code: Option<i32>, text: &str) -> Result<Winget, WingetError> {
    use crate::tools::WingetOutcome;
    if code == Some(0) {
        return Ok(Winget::Installed);
    }
    let outcome = match crate::tools::winget_exit_outcome(code) {
        WingetOutcome::Failed if crate::tools::winget_already_installed(text) => {
            WingetOutcome::AlreadyInstalled
        }
        outcome => outcome,
    };
    let error = match outcome {
        WingetOutcome::AlreadyInstalled => return Ok(Winget::AlreadyThere),
        WingetOutcome::RestartToFinish => msg!(
            "Windows needs a restart to finish this install. Restart the PC, then check again."
        ),
        WingetOutcome::Cancelled => msg!(
            "The install was cancelled, so nothing was changed. Press Install again and choose Yes on Windows' prompt."
        ),
        WingetOutcome::Blocked => msg!(
            "Another installer is running or Windows blocked this one. Wait for it to finish, then press Install again."
        ),
        WingetOutcome::Failed => {
            let code = code.map_or("none".to_owned(), |code| format!("{:#010X}", code as u32));
            msg!("winget could not install this runtime (exit code {code}); the log has winget's own message.")
        }
    };
    Err((outcome, error))
}

fn install_directx9(log: &Log) -> Result<(), String> {
    use crate::tools::WingetOutcome;
    let first = winget(DIRECTX_WINGET, false, log);
    if directx9() {
        return Ok(());
    }
    match first {
        Ok(Winget::AlreadyThere) => {
            log("winget lists the DirectX runtime as installed, but its files are missing from Windows' system folders: installing it again with --force.".into());
            let again = winget(DIRECTX_WINGET, true, log);
            if directx9() {
                return Ok(());
            }
            if let Err((WingetOutcome::Cancelled, error)) = again {
                return Err(error);
            }
        }
        Ok(Winget::Installed) => log(
            "winget installed the DirectX runtime, but its files are missing from Windows' system folders.".into(),
        ),
        Err((WingetOutcome::Cancelled, error)) => return Err(error),
        Err(_) => {}
    }
    log("Installing Microsoft's full DirectX June 2010 redistributable from download.microsoft.com instead.".into());
    directx_from_microsoft(log)?;
    if directx9() {
        Ok(())
    } else {
        Err(msg!("The DirectX runtime installed, but its files are still missing from Windows' system folders. Restart the PC, then check again."))
    }
}

fn directx_from_microsoft(log: &Log) -> Result<(), String> {
    let work = dir().join("download").join("directx");
    let _ = fs::remove_dir_all(&work);
    fs::create_dir_all(&work).map_err(|e| e.to_string())?;
    let result = directx_in(&work, log);
    let _ = fs::remove_dir_all(&work);
    result
}

fn directx_in(work: &Path, log: &Log) -> Result<(), String> {
    let package = work.join("directx_Jun2010_redist.exe");
    let fetched = download(DIRECTX_URL, &package, DIRECTX_MAX, None)
        .and_then(|()| signed_by(&package, "Microsoft Corporation"));
    if let Err(error) = fetched {
        log(format!(
            "Microsoft's DirectX redistributable was not used: {error}"
        ));
        return Err(msg!("Could not download Microsoft's DirectX installer, or it was not signed by Microsoft, so nothing was installed. Check the internet connection, then try again."));
    }
    let files = work.join("files");
    fs::create_dir_all(&files).map_err(|e| e.to_string())?;
    unpack_directx(&package, &files, log)?;
    let setup = files.join("DXSETUP.exe");
    if let Err(error) = signed_by(&setup, "Microsoft Corporation") {
        log(format!("DXSETUP.exe was not run: {error}"));
        return Err(msg!(
            "Microsoft's DirectX installer did not unpack as expected, so nothing was installed."
        ));
    }
    let code = run_elevated(&setup, "/silent")?;
    log(format!("DXSETUP.exe /silent ended with code {code}."));
    match code {
        0 => Ok(()),
        1223 => Err(msg!(
            "The install was cancelled, so nothing was changed. Press Install again and choose Yes on Windows' prompt."
        )),
        _ => Err(msg!("Microsoft's DirectX installer could not finish. The launcher log has its exit code.")),
    }
}

fn unpack_directx(package: &Path, files: &Path, log: &Log) -> Result<(), String> {
    let target = format!("/T:\"{}\"", files.display());
    let mut c = Command::new(package);
    c.stdin(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.raw_arg("/Q").raw_arg(&target);
    }
    #[cfg(not(windows))]
    c.arg("/Q").arg(&target);
    crate::platform::configure_background_command(&mut c);
    let code = match c.status() {
        Ok(status) => status.code().unwrap_or(-1),
        Err(error) if crate::platform::needs_elevation(&error) => {
            run_elevated(package, &format!("/Q {target}"))?
        }
        Err(error) => {
            log(format!(
                "The DirectX redistributable could not unpack: {error}"
            ));
            return Err(msg!("Microsoft's DirectX installer did not unpack as expected, so nothing was installed."));
        }
    };
    if code != 0 || !files.join("DXSETUP.exe").is_file() {
        log(format!(
            "Unpacking the DirectX redistributable ended with code {code}."
        ));
        return Err(msg!(
            "Microsoft's DirectX installer did not unpack as expected, so nothing was installed."
        ));
    }
    Ok(())
}

fn install_vcredist(log: &Log) -> Result<(), String> {
    let first = winget(VCREDIST_WINGET, false, log);
    if vcredist().0 {
        return Ok(());
    }
    let work = dir().join("download");
    fs::create_dir_all(&work).map_err(|e| e.to_string())?;
    let exe = work.join("vc_redist.x64.exe");
    download(VCREDIST_URL, &exe, 64 << 20, None).map_err(|e| {
        format!(
            "{e} (winget: {})",
            first.err().map(|(_, error)| error).unwrap_or_default()
        )
    })?;
    signed_by(&exe, "Microsoft Corporation")?;
    let code = run_elevated(&exe, "/install /quiet /norestart")?;
    let _ = fs::remove_file(&exe);
    if !matches!(code, 0 | 1638 | 3010) {
        return Err(format!("the Visual C++ installer ended with code {code}"));
    }
    if vcredist().0 {
        Ok(())
    } else {
        Err("installed, but Windows does not list it yet: restart the PC".into())
    }
}

fn install_agility(ports: &[PathBuf]) -> Result<(), String> {
    let target = agility_dir();
    if !agility() {
        let work = dir().join("download");
        fs::create_dir_all(&work).map_err(|e| e.to_string())?;
        let package = work.join(format!("microsoft.direct3d.d3d12.{AGILITY_VERSION}.nupkg"));
        download(&agility_url(), &package, AGILITY_MAX, Some(AGILITY_SHA256))?;
        let file = File::open(&package).map_err(|e| e.to_string())?;
        let mut zip = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
        fs::create_dir_all(&target).map_err(|e| e.to_string())?;
        for dll in AGILITY_DLLS {
            let mut entry = zip
                .by_name(&format!("build/native/bin/x64/{dll}"))
                .map_err(|_| format!("{dll} is missing from the package"))?;
            let mut out = File::create(target.join(dll)).map_err(|e| e.to_string())?;
            std::io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
        }
        let _ = fs::remove_file(&package);
    }
    for port in ports {
        let beside = port.join("D3D12");
        if AGILITY_DLLS.iter().all(|d| beside.join(d).is_file()) {
            continue;
        }
        if fs::create_dir_all(&beside).is_ok() {
            for dll in AGILITY_DLLS {
                let _ = fs::copy(target.join(dll), beside.join(dll));
            }
        }
    }
    Ok(())
}

fn download(url: &str, to: &Path, max: u64, sha256: Option<&str>) -> Result<(), String> {
    let response = crate::net::agent()
        .get(url)
        .set("User-Agent", crate::brand::USER_AGENT)
        .timeout(Duration::from_secs(900))
        .call()
        .map_err(|e| match e {
            ureq::Error::Status(code, _) => format!("the server answered {code}: nothing was kept"),
            other => format!("could not download ({other}): nothing was kept"),
        })?;
    let partial = to.with_extension("part");
    let mut body = response.into_reader();
    let mut out = File::create(&partial).map_err(|e| e.to_string())?;
    let mut digest = ring::digest::Context::new(&ring::digest::SHA256);
    let mut buffer = vec![0u8; 1 << 20];
    let mut got = 0u64;
    loop {
        let read = body.read(&mut buffer).map_err(|e| {
            let _ = fs::remove_file(&partial);
            format!("the download stopped ({e}): nothing was kept")
        })?;
        if read == 0 {
            break;
        }
        got += read as u64;
        if got > max {
            drop(out);
            let _ = fs::remove_file(&partial);
            return Err("the download is larger than expected: nothing was kept".into());
        }
        digest.update(&buffer[..read]);
        out.write_all(&buffer[..read]).map_err(|e| e.to_string())?;
    }
    drop(out);
    if let Some(expected) = sha256 {
        let hash: String = digest
            .finish()
            .as_ref()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        if hash != expected {
            let _ = fs::remove_file(&partial);
            return Err(format!(
                "the file is not the expected one (SHA-256 {hash}): nothing was kept"
            ));
        }
    }
    fs::rename(&partial, to).map_err(|e| e.to_string())
}

#[cfg(windows)]
fn signed_by(path: &Path, signer: &str) -> Result<(), String> {
    const SCRIPT: &str = "$s = Get-AuthenticodeSignature -LiteralPath $env:DVR_SIGNED_FILE; if ($s.Status -ne 'Valid') { 'status:' + $s.Status } else { 'signer:' + $s.SignerCertificate.GetNameInfo('SimpleName', $false) }";
    let powershell = system32().join(r"WindowsPowerShell\v1.0\powershell.exe");
    let mut c = Command::new(powershell);
    c.args([
        "-NoProfile",
        "-NonInteractive",
        "-ExecutionPolicy",
        "Bypass",
        "-Command",
        SCRIPT,
    ])
    .env("DVR_SIGNED_FILE", path)
    .stdin(Stdio::null());
    crate::platform::configure_background_command(&mut c);
    let out = c
        .output()
        .map_err(|e| format!("the signature check did not run ({e})"))?;
    let text = String::from_utf8_lossy(&out.stdout);
    let line = text.trim();
    match line.strip_prefix("signer:").map(str::trim) {
        Some(s) if s == signer => Ok(()),
        Some(s) => Err(format!(
            "the installer is signed by \"{s}\", not {signer}: not run"
        )),
        None => Err(format!(
            "the installer is not validly signed ({}): not run",
            line.strip_prefix("status:").unwrap_or("unknown")
        )),
    }
}

#[cfg(not(windows))]
fn signed_by(_path: &Path, _signer: &str) -> Result<(), String> {
    Err("Windows only".into())
}

#[cfg(windows)]
fn run_elevated(exe: &Path, args: &str) -> Result<i32, String> {
    const SCRIPT: &str = "try { $p = Start-Process -FilePath $env:DVR_RUN_FILE -ArgumentList $env:DVR_RUN_ARGS -Verb RunAs -Wait -PassThru -ErrorAction Stop } catch { exit 1223 }; exit $p.ExitCode";
    let powershell = system32().join(r"WindowsPowerShell\v1.0\powershell.exe");
    let mut c = Command::new(powershell);
    c.args([
        "-NoProfile",
        "-NonInteractive",
        "-ExecutionPolicy",
        "Bypass",
        "-Command",
        SCRIPT,
    ])
    .env("DVR_RUN_FILE", exe)
    .env("DVR_RUN_ARGS", args)
    .stdin(Stdio::null());
    crate::platform::configure_background_command(&mut c);
    let status = c
        .status()
        .map_err(|e| format!("the installer did not start ({e})"))?;
    status
        .code()
        .ok_or_else(|| "the installer was stopped".to_string())
}

#[cfg(not(windows))]
fn run_elevated(_exe: &Path, _args: &str) -> Result<i32, String> {
    Err("Windows only".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_reg_query_values() {
        let text = "\r\nHKEY_LOCAL_MACHINE\\SOFTWARE\\Microsoft\\VisualStudio\\14.0\\VC\\Runtimes\\X64\r\n    Installed    REG_DWORD    0x1\r\n    Version    REG_SZ    v14.44.35211.00\r\n";
        assert_eq!(parse_reg_value(text, "Installed").as_deref(), Some("0x1"));
        assert_eq!(
            parse_reg_value(text, "Version").as_deref(),
            Some("v14.44.35211.00")
        );
        assert_eq!(parse_reg_value(text, "Missing"), None);
    }

    #[test]
    fn agility_comes_from_nuget_over_https() {
        assert!(agility_url().starts_with("https://api.nuget.org/"));
        assert_eq!(AGILITY_SHA256.len(), 64);
    }

    #[test]
    fn unknown_runtimes_are_refused() {
        let log: Log = std::sync::Arc::new(|_| {});
        assert!(start_install("evil", Vec::new(), &Ctx::new(|| {}), log).is_err());
    }

    #[test]
    fn winget_is_read_from_its_exit_code_not_its_words() {
        use crate::tools::WingetOutcome;
        let words = "Found an existing package already installed. Trying to upgrade the installed package... | No available upgrade found. | No newer package versions are available from the configured sources.";
        assert_eq!(winget_result(Some(0), ""), Ok(Winget::Installed));
        assert_eq!(
            winget_result(Some(-1978335189), words),
            Ok(Winget::AlreadyThere)
        );
        assert_eq!(
            winget_result(Some(0x8A15_0061_u32 as i32), ""),
            Ok(Winget::AlreadyThere)
        );
        assert_eq!(
            winget_result(Some(0x8A15_010D_u32 as i32), ""),
            Ok(Winget::AlreadyThere)
        );
        let (outcome, error) = winget_result(Some(0x8A15_0011_u32 as i32), words).unwrap_err();
        assert_eq!(outcome, WingetOutcome::Failed);
        assert!(error.contains("0x8A150011"), "{error}");
        assert!(!error.contains("upgrade"), "{error}");
        assert_eq!(
            winget_result(Some(1223), "").unwrap_err().0,
            WingetOutcome::Cancelled
        );
    }

    #[test]
    fn directx_needs_its_files_in_both_system_folders() {
        let windows = std::env::temp_dir().join(format!("dvr-directx-{}", std::process::id()));
        let _ = fs::remove_dir_all(&windows);
        let system = windows.join("System32");
        fs::create_dir_all(&system).unwrap();
        assert!(!directx9_in(&windows));
        for file in DIRECTX_FILES {
            fs::write(system.join(file), b"MZ").unwrap();
        }
        assert!(directx9_in(&windows));
        let wow = windows.join("SysWOW64");
        fs::create_dir_all(&wow).unwrap();
        assert!(!directx9_in(&windows));
        fs::write(wow.join(DIRECTX_FILES[0]), b"MZ").unwrap();
        assert!(!directx9_in(&windows));
        fs::write(wow.join(DIRECTX_FILES[1]), b"MZ").unwrap();
        assert!(directx9_in(&windows));
        assert!(DIRECTX_URL.starts_with("https://download.microsoft.com/"));
        assert!(DIRECTX_URL.ends_with("/directx_Jun2010_redist.exe"));
        let _ = fs::remove_dir_all(&windows);
    }

    #[test]
    #[ignore]
    fn print_this_pc() {
        println!("{}", serde_json::to_string_pretty(&report()).unwrap());
    }
}
