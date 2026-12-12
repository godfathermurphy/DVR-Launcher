use serde::Serialize;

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
}

const MIN_NVIDIA: (u32, u32) = (572, 16);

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

fn running(list: &[(&str, &'static str)], processes: &[String]) -> Vec<&'static str> {
    let mut found: Vec<&'static str> = list
        .iter()
        .filter(|(exe, _)| processes.iter().any(|p| p.eq_ignore_ascii_case(exe)))
        .map(|(_, name)| *name)
        .collect();
    found.dedup();
    found
}

pub(crate) fn checks(
    nvidia_driver: Option<&str>,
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
        });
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
    });
    let overlays = running(OVERLAYS, processes);
    if !overlays.is_empty() {
        out.push(Check {
            id: "overlays",
            status: Status::Warn,
            value: Some(overlays.join(", ")),
        });
    }
    out
}

#[cfg(windows)]
pub(crate) fn processes() -> Vec<String> {
    let mut c = std::process::Command::new("tasklist");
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
        let c = checks(Some("32.0.15.6094"), Some(false), &procs);
        let get = |id: &str| c.iter().find(|x| x.id == id).unwrap();
        assert_eq!(get("driver").status, Status::Warn);
        assert_eq!(get("driver").value.as_deref(), Some("560.94"));
        assert_eq!(get("hags").status, Status::Warn);
        assert_eq!(get("remappers").value.as_deref(), Some("DS4Windows"));
        assert_eq!(
            get("overlays").value.as_deref(),
            Some("RivaTuner Statistics Server")
        );
        let clean = checks(None, None, &[]);
        assert!(clean
            .iter()
            .all(|x| x.id != "hags" && x.id != "driver" && x.id != "overlays"));
    }
}
