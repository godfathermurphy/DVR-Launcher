use serde::Serialize;

use crate::system::Vendor;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Status {
    Ok,
    Warn,
    Info,
}

#[derive(Debug, Serialize, PartialEq)]
pub(crate) struct Check {
    pub id: &'static str,
    pub status: Status,
    pub value: Option<String>,
    pub port: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fix: Option<&'static str>,
}

pub(crate) struct Card<'a> {
    pub vendor: Vendor,
    pub driver: &'a str,
}

const MIN_NVIDIA: (u32, u32) = (572, 16);
const MEMORY_NEEDED_GB: f64 = 48.0;
const PAGE_FILE_FLOOR_GB: f64 = 4.0;
const FREE_WANTED_GB: f64 = 20.0;
const MEMORY_KEY: &str = r"HKLM\SYSTEM\CurrentControlSet\Control\Session Manager\Memory Management";
const GRAPHICS_KEY: &str = r"HKLM\SYSTEM\CurrentControlSet\Control\GraphicsDrivers";

const ADRENALIN: &[(&str, &str)] = &[
    ("32.0.32029.2010", "26.11.2"),
    ("32.0.21045.29003", "26.11.2"),
    ("32.0.32015.16001", "26.11.1"),
    ("32.0.21045.26001", "26.11.1"),
    ("32.0.32015.12012", "26.10.2"),
    ("32.0.21045.20006", "26.10.2"),
    ("32.0.32015.7029", "26.10.1"),
    ("32.0.21045.16010", "26.10.1"),
    ("32.0.32015.2008", "26.9.2"),
    ("32.0.21045.11001", "26.9.2"),
    ("32.0.31041.3013", "26.9.1"),
    ("32.0.21045.9003", "26.9.1"),
    ("32.0.31041.1004", "26.8.1"),
    ("32.0.21045.5002", "26.8.1"),
    ("32.0.31035.1003", "26.7.1"),
    ("32.0.21045.1000", "26.7.1"),
    ("32.0.23033.1002", "26.3.1"),
    ("32.0.21043.5001", "26.3.1"),
    ("32.0.21025.10016", "25.9.1"),
];

const OLD_DRIVER: &[&str] = &["amd driver is older than", "no usable d3d12 device"];

const REMAPPERS: &[(&str, &str)] = &[
    ("ds4windows.exe", "DS4Windows"),
    ("dsx.exe", "DSX"),
    ("rewasd.exe", "reWASD"),
    ("rewasdengine.exe", "reWASD"),
    ("x360ce.exe", "x360ce"),
    ("joytokey.exe", "JoyToKey"),
    ("antimicrox.exe", "AntiMicroX"),
];

const OVERLAYS: &[(&str, &str)] = &[
    ("rtss.exe", "RivaTuner Statistics Server"),
    ("msiafterburner.exe", "MSI Afterburner"),
];

#[derive(Debug, PartialEq)]
enum PageFile {
    Managed,
    Fixed(f64),
}

fn page_file(setting: &str) -> PageFile {
    let mut total = 0.0;
    for entry in setting.split("\\0").map(str::trim) {
        let sizes: Vec<f64> = entry
            .rsplit_once(".sys")
            .map_or("", |(_, sizes)| sizes)
            .split_whitespace()
            .filter_map(|size| size.parse().ok())
            .collect();
        if entry.is_empty() {
            continue;
        }
        match sizes.last() {
            Some(most) if *most > 0.0 && !entry.starts_with('?') => total += most / 1024.0,
            _ => return PageFile::Managed,
        }
    }
    PageFile::Fixed(total)
}

pub(crate) struct Room {
    pub page_file: Option<String>,
    pub ram_gb: Option<f64>,
    pub free_gb: Option<f64>,
}

impl Room {
    pub(crate) fn here(ram_gb: Option<f64>, dir: &std::path::Path) -> Self {
        Self {
            page_file: crate::dvr_runtimes::reg_text(MEMORY_KEY, "PagingFiles"),
            ram_gb: ram_gb.filter(|gb| *gb > 0.0),
            free_gb: crate::platform::free_bytes(dir).map(|bytes| bytes as f64 / 1e9),
        }
    }
}

pub(crate) fn room(found: &Room) -> Vec<Check> {
    let mut out = Vec::new();
    if let Some(setting) = &found.page_file {
        let small = match page_file(setting) {
            PageFile::Managed => None,
            PageFile::Fixed(gb) => {
                let wanted =
                    (MEMORY_NEEDED_GB - found.ram_gb.unwrap_or(16.0)).max(PAGE_FILE_FLOOR_GB);
                (gb + 0.5 < wanted).then_some(gb)
            }
        };
        out.push(Check {
            id: "pagefile",
            status: if small.is_some() {
                Status::Warn
            } else {
                Status::Ok
            },
            value: small.map(|gb| format!("{gb:.0}")),
            port: None,
            fix: small.map(|_| "pagefile"),
        });
    }
    if let Some(free) = found.free_gb {
        out.push(Check {
            id: "space",
            status: if free < FREE_WANTED_GB {
                Status::Warn
            } else {
                Status::Ok
            },
            value: Some(format!("{free:.0}")),
            port: None,
            fix: None,
        });
    }
    out
}

fn fix_arguments(id: &str) -> Option<[&'static str; 9]> {
    Some(match id {
        "pagefile" => [
            "add",
            MEMORY_KEY,
            "/v",
            "PagingFiles",
            "/t",
            "REG_MULTI_SZ",
            "/d",
            r"?:\pagefile.sys",
            "/f",
        ],
        "hags" => [
            "add",
            GRAPHICS_KEY,
            "/v",
            "HwSchMode",
            "/t",
            "REG_DWORD",
            "/d",
            "2",
            "/f",
        ],
        _ => return None,
    })
}

pub(crate) fn fix(id: &str) -> Result<(), String> {
    let arguments = fix_arguments(id).ok_or_else(|| format!("Unknown check: {id}"))?;
    let program = crate::dvr_runtimes::system32().join("reg.exe");
    let mut command = std::process::Command::new(program);
    command.args(arguments);
    match crate::platform::run_elevated(&command, |_| {}) {
        Ok(status) if status.success() => Ok(()),
        Ok(status) => Err(format!("Windows did not take the change ({status}).")),
        Err(error) => Err(error.say("reg.exe")),
    }
}

pub(crate) fn nvidia_version(windows_version: &str) -> Option<(u32, u32)> {
    let parts: Vec<u32> = windows_version
        .split('.')
        .map(|p| p.trim().parse().ok())
        .collect::<Option<_>>()?;
    let [_, _, c, d] = parts[..] else {
        return None;
    };
    let joined = (c % 10) * 10000 + d;
    Some((joined / 100, joined % 100))
}

pub(crate) fn adrenalin(windows_version: &str) -> Option<&'static str> {
    let version = windows_version.trim().trim_end_matches('.');
    ADRENALIN
        .iter()
        .find(|(windows, _)| *windows == version)
        .map(|(_, public)| *public)
}

pub(crate) fn names_old_driver(line: &str) -> bool {
    let line = line.to_ascii_lowercase();
    OLD_DRIVER.iter().any(|needle| line.contains(needle))
}

fn running(list: &[(&str, &'static str)], processes: &[String]) -> Vec<&'static str> {
    let mut found: Vec<&'static str> = list
        .iter()
        .filter(|(exe, _)| processes.iter().any(|p| p.eq_ignore_ascii_case(exe)))
        .map(|(_, name)| *name)
        .collect();
    found.dedup();
    found
}

fn card_row(card: Card, old_driver_port: Option<&str>) -> Option<Check> {
    let id = match card.vendor {
        Vendor::Amd => "amdDriver",
        Vendor::Intel => "intelDriver",
        _ => return None,
    };
    let driver = card.driver.trim().trim_end_matches('.');
    if driver.is_empty() {
        return None;
    }
    let value = match (card.vendor, adrenalin(driver)) {
        (Vendor::Amd, Some(public)) => format!("Adrenalin {public} ({driver})"),
        _ => driver.to_string(),
    };
    Some(Check {
        id,
        status: if old_driver_port.is_some() {
            Status::Warn
        } else {
            Status::Ok
        },
        value: Some(value),
        port: old_driver_port.map(str::to_owned),
        fix: None,
    })
}

pub(crate) fn checks(
    nvidia_driver: Option<&str>,
    card: Option<Card>,
    old_driver_port: Option<&str>,
    hags_on: Option<bool>,
    processes: &[String],
) -> Vec<Check> {
    let mut out = Vec::new();
    if let Some(version) = nvidia_driver.and_then(nvidia_version) {
        out.push(Check {
            id: "driver",
            status: if version >= MIN_NVIDIA {
                Status::Ok
            } else {
                Status::Warn
            },
            value: Some(format!("{}.{:02}", version.0, version.1)),
            port: None,
            fix: None,
        });
    }
    if nvidia_driver.is_some() {
        out.push(Check {
            id: "hags",
            status: match hags_on {
                Some(true) => Status::Ok,
                Some(false) => Status::Warn,
                None => Status::Info,
            },
            value: None,
            port: None,
            fix: (hags_on == Some(false)).then_some("hags"),
        });
    } else if let Some(row) = card.and_then(|card| card_row(card, old_driver_port)) {
        out.push(row);
    }
    let remappers = running(REMAPPERS, processes);
    out.push(Check {
        id: "remappers",
        status: if remappers.is_empty() {
            Status::Ok
        } else {
            Status::Warn
        },
        value: (!remappers.is_empty()).then(|| remappers.join(", ")),
        port: None,
        fix: None,
    });
    let overlays = running(OVERLAYS, processes);
    if !overlays.is_empty() {
        out.push(Check {
            id: "overlays",
            status: Status::Warn,
            value: Some(overlays.join(", ")),
            port: None,
            fix: None,
        });
    }
    out
}

#[cfg(windows)]
pub(crate) fn processes() -> Vec<String> {
    let mut c = std::process::Command::new(crate::platform::system_tool("tasklist.exe"));
    c.args(["/fo", "csv", "/nh"])
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    crate::platform::configure_background_command(&mut c);
    let Ok(out) = c.output() else {
        return Vec::new();
    };
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|line| line.split("\",\"").next())
        .map(|name| name.trim_matches('"').to_ascii_lowercase())
        .filter(|name| !name.is_empty())
        .collect()
}

#[cfg(not(windows))]
pub(crate) fn processes() -> Vec<String> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nvidia_versions_come_from_the_windows_driver_version() {
        assert_eq!(nvidia_version("32.0.15.7216"), Some((572, 16)));
        assert_eq!(nvidia_version("32.0.15.6094"), Some((560, 94)));
        assert_eq!(nvidia_version("garbage"), None);
    }

    #[test]
    fn checks_name_what_is_wrong() {
        let procs = vec![
            "explorer.exe".to_string(),
            "DS4Windows.exe".to_string(),
            "rtss.exe".to_string(),
        ];
        let c = checks(Some("32.0.15.6094"), None, None, Some(false), &procs);
        let get = |id: &str| c.iter().find(|x| x.id == id).unwrap();
        assert_eq!(get("driver").status, Status::Warn);
        assert_eq!(get("driver").value.as_deref(), Some("560.94"));
        assert_eq!(get("hags").status, Status::Warn);
        assert_eq!(get("remappers").value.as_deref(), Some("DS4Windows"));
        assert_eq!(
            get("overlays").value.as_deref(),
            Some("RivaTuner Statistics Server")
        );
        let clean = checks(None, None, None, None, &[]);
        assert!(clean
            .iter()
            .all(|x| x.id != "hags" && x.id != "driver" && x.id != "overlays"));
    }

    #[test]
    fn a_small_page_file_and_a_full_drive_are_told_with_a_fix() {
        assert_eq!(page_file(r"?:\pagefile.sys"), PageFile::Managed);
        assert_eq!(page_file(r"C:\pagefile.sys 0 0"), PageFile::Managed);
        assert_eq!(
            page_file(r"C:\pagefile.sys 4096 8192\0D:\pagefile.sys 1024 2048"),
            PageFile::Fixed(10.0)
        );
        assert_eq!(page_file(""), PageFile::Fixed(0.0));
        let of = |page_file: &str, ram: f64, free: f64| {
            room(&Room {
                page_file: Some(page_file.to_owned()),
                ram_gb: Some(ram),
                free_gb: Some(free),
            })
        };
        let bad = of(r"C:\pagefile.sys 4096 8192", 16.0, 9.0);
        assert_eq!(
            (
                bad[0].id,
                bad[0].status,
                bad[0].value.as_deref(),
                bad[0].fix
            ),
            ("pagefile", Status::Warn, Some("8"), Some("pagefile"))
        );
        assert_eq!((bad[1].id, bad[1].status), ("space", Status::Warn));
        let good = of(r"C:\pagefile.sys 4096 8192", 64.0, 300.0);
        assert!(good
            .iter()
            .all(|c| c.status == Status::Ok && c.fix.is_none()));
        assert_eq!(of("", 64.0, 300.0)[0].status, Status::Warn);
        let unread = room(&Room {
            page_file: None,
            ram_gb: None,
            free_gb: None,
        });
        assert!(unread.is_empty());
        assert!(fix_arguments("pagefile").is_some() && fix_arguments("hags").is_some());
        assert!(fix_arguments("driver").is_none());
        let off = checks(Some("32.0.15.7216"), None, None, Some(false), &[]);
        assert_eq!(
            off.iter().find(|c| c.id == "hags").unwrap().fix,
            Some("hags")
        );
    }

    #[test]
    fn amd_windows_versions_get_their_adrenalin_name() {
        assert_eq!(adrenalin("32.0.32029.2010"), Some("26.11.2"));
        assert_eq!(adrenalin("32.0.21045.29003"), Some("26.11.2"));
        assert_eq!(adrenalin("32.0.32015.16001"), Some("26.11.1"));
        assert_eq!(adrenalin("32.0.21045.26001"), Some("26.11.1"));
        assert_eq!(adrenalin("32.0.31041.3013."), Some("26.9.1"));
        assert_eq!(adrenalin("32.0.21025.10016"), Some("25.9.1"));
        assert_eq!(adrenalin("32.0.23033.1002"), Some("26.3.1"));
        assert_eq!(adrenalin("32.0.40001.1"), None);
    }

    #[test]
    fn amd_and_intel_cards_get_a_driver_row_that_warns_only_when_a_port_does() {
        let amd = |driver| Card {
            vendor: Vendor::Amd,
            driver,
        };
        let c = checks(None, Some(amd("32.0.32029.2010")), None, None, &[]);
        let row = c.iter().find(|x| x.id == "amdDriver").unwrap();
        assert_eq!(row.status, Status::Ok);
        assert_eq!(
            row.value.as_deref(),
            Some("Adrenalin 26.11.2 (32.0.32029.2010)")
        );
        assert!(c.iter().all(|x| x.id != "hags" && x.id != "driver"));

        let c = checks(
            None,
            Some(amd("32.0.23033.1002")),
            Some("larp-amd"),
            None,
            &[],
        );
        let row = c.iter().find(|x| x.id == "amdDriver").unwrap();
        assert_eq!(row.status, Status::Warn);
        assert_eq!(row.port.as_deref(), Some("larp-amd"));

        let c = checks(None, Some(amd("32.0.40001.1")), None, None, &[]);
        let row = c.iter().find(|x| x.id == "amdDriver").unwrap();
        assert_eq!(row.value.as_deref(), Some("32.0.40001.1"));

        let arc = Card {
            vendor: Vendor::Intel,
            driver: "32.0.101.9261",
        };
        let c = checks(None, Some(arc), None, None, &[]);
        let row = c.iter().find(|x| x.id == "intelDriver").unwrap();
        assert_eq!(
            (row.status, row.value.as_deref()),
            (Status::Ok, Some("32.0.101.9261"))
        );

        let with_nvidia = checks(
            Some("32.0.15.7216"),
            Some(amd("32.0.32029.2010")),
            Some("larp-amd"),
            Some(true),
            &[],
        );
        assert!(with_nvidia.iter().all(|x| x.id != "amdDriver"));
        assert!(with_nvidia.iter().all(|x| x.port.is_none()));

        let blank = checks(None, Some(amd(" ")), None, None, &[]);
        assert!(blank.iter().all(|x| x.id != "amdDriver"));
        let other = Card {
            vendor: Vendor::Other,
            driver: "1.2.3.4",
        };
        assert!(checks(None, Some(other), None, None, &[])
            .iter()
            .all(|x| x.id == "remappers"));
    }

    #[test]
    fn only_a_port_line_about_an_old_driver_counts() {
        assert!(names_old_driver("WARN larp_gpu::host: the AMD driver is older than those larp-amd is tested with (it offers no byte offset views on this card; Adrenalin 26.11 does): update it"));
        assert!(names_old_driver("ERROR larp: no usable D3D12 device"));
        assert!(!names_old_driver(
            "INFO skipping adapter without enhanced barriers: Intel(R) UHD Graphics 770"
        ));
        assert!(!names_old_driver(
            "INFO host device: AMD GPU detected driver=32.0.32029.2010"
        ));
    }
}
