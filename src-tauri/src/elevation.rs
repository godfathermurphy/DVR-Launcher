use std::path::Path;

pub(crate) const CANCELLED: i32 = 1223;
const POLICY_KEY: &str = r"SYSTEM\CurrentControlSet\Control\CI\Policy";
const POLICY_STATE: &str = "VerifiedAndReputablePolicyState";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Block {
    AppControl,
    Harmful,
    Unchecked,
    Antivirus,
    Policy,
    Signature,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum NotRun {
    Refused,
    Blocked(Block),
    Failed(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SmartAppControl {
    Off,
    On,
    Evaluation,
}

pub(crate) fn block_of(code: i32) -> Option<Block> {
    match code {
        4551 | 4580 | 4582 | 4583 => Some(Block::AppControl),
        4556..=4558 => Some(Block::Harmful),
        4559 | 4581 => Some(Block::Unchecked),
        225 | 226 => Some(Block::Antivirus),
        1260 => Some(Block::Policy),
        577 => Some(Block::Signature),
        _ => None,
    }
}

pub(crate) fn not_run(code: i32, error: impl FnOnce() -> String) -> NotRun {
    if code == CANCELLED {
        return NotRun::Refused;
    }
    block_of(code).map_or_else(|| NotRun::Failed(error()), NotRun::Blocked)
}

pub(crate) fn not_started(error: &std::io::Error) -> NotRun {
    match error.raw_os_error().filter(|_| cfg!(windows)) {
        Some(code) => not_run(code, || error.to_string()),
        None => NotRun::Failed(error.to_string()),
    }
}

pub(crate) fn blocked_start(error: &std::io::Error, program: &str) -> Option<String> {
    match not_started(error) {
        NotRun::Blocked(block) => Some(blocked(block, smart_app_control(), program)),
        NotRun::Refused | NotRun::Failed(_) => None,
    }
}

pub(crate) fn antivirus_took(error: &str, name: &str) -> Option<String> {
    ["(os error 225)", "(os error 226)"]
        .iter()
        .any(|code| error.contains(code))
        .then(|| blocked(Block::Antivirus, None, name))
}

impl NotRun {
    pub(crate) fn say(&self, program: &str) -> String {
        match self {
            NotRun::Refused => msg!("{program} needs administrator rights, and Windows' prompt was answered No or closed, so it did not run and nothing was changed."),
            NotRun::Blocked(block) => blocked(*block, smart_app_control(), program),
            NotRun::Failed(error) => msg!("Could not start {program}: {error}"),
        }
    }
}

pub(crate) fn start_detached(
    command: std::process::Command,
    say: impl FnOnce(NotRun) -> String + Send + 'static,
) -> Result<(), String> {
    let (sender, answer) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let started = sender.clone();
        let result = crate::platform::run_elevated(&command, move |_| {
            let _ = started.send(Ok(()));
        });
        if let Err(not) = result {
            let _ = sender.send(Err(say(not)));
        }
    });
    answer.recv().unwrap_or(Ok(()))
}

pub(crate) fn blocked(block: Block, sac: Option<SmartAppControl>, program: &str) -> String {
    match block {
        Block::AppControl if sac == Some(SmartAppControl::On) => msg!("Smart App Control stopped {program}. While it is On, Windows runs only programs that are signed or that Microsoft already knows, and this one is neither; that alone does not make it harmful. Your choices: keep Smart App Control On and use a signed version when there is one, or decide yourself in Windows Security, App & browser control, Smart App Control. DVR does not change this setting."),
        Block::AppControl => msg!("Windows stopped {program} with an App Control policy. On a school or work PC its administrator sets that policy, so ask them; on your own PC, look in Windows Security, App & browser control. DVR does not change these settings."),
        Block::Harmful => msg!("Windows stopped {program} because Microsoft's reputation check marks it as harmful or unwanted. DVR does not start it another way. Get the program again from its official page."),
        Block::Unchecked => msg!("Windows stopped {program} because it could not check it with Microsoft's reputation service. Check the internet connection, then try again."),
        Block::Antivirus => msg!("Your antivirus stopped {program} or removed it as a threat. Open Windows Security, Protection history, to see what it found and what you can choose there. DVR never adds antivirus exclusions."),
        Block::Policy => msg!("A policy set by this PC's administrator stops {program}. Ask the administrator; DVR does not change policies."),
        Block::Signature => msg!("Windows could not check the digital signature of {program}, so the file may be damaged or changed. Get it again from its official page."),
    }
}

pub(crate) fn smart_app_control_from(value: Option<u32>) -> Option<SmartAppControl> {
    match value? {
        0 => Some(SmartAppControl::Off),
        1 => Some(SmartAppControl::On),
        2 => Some(SmartAppControl::Evaluation),
        _ => None,
    }
}

pub(crate) fn smart_app_control() -> Option<SmartAppControl> {
    smart_app_control_from(crate::platform::registry_dword(
        true,
        POLICY_KEY,
        POLICY_STATE,
    ))
}

pub(crate) fn zone_text(bytes: &[u8]) -> String {
    match bytes {
        [0xFF, 0xFE, rest @ ..] => {
            let units: Vec<u16> = rest
                .chunks_exact(2)
                .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
                .collect();
            String::from_utf16_lossy(&units)
        }
        [0xEF, 0xBB, 0xBF, rest @ ..] => String::from_utf8_lossy(rest).into_owned(),
        _ => String::from_utf8_lossy(bytes).into_owned(),
    }
}

pub(crate) fn zone_id(text: &str) -> Option<u32> {
    text.lines().find_map(|line| {
        let (key, value) = line.split_once('=')?;
        if key.trim().eq_ignore_ascii_case("ZoneId") {
            value.trim().parse().ok()
        } else {
            None
        }
    })
}

pub(crate) fn marked(zone: Option<&str>) -> bool {
    zone.is_some_and(|text| zone_id(text).is_none_or(|id| id >= 3))
}

pub(crate) fn has_mark_of_the_web(path: &Path) -> bool {
    marked(
        crate::platform::zone_identifier(path)
            .map(|bytes| zone_text(&bytes))
            .as_deref(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_answers_become_a_refusal_a_block_or_a_plain_failure() {
        assert_eq!(not_run(1223, || "x".into()), NotRun::Refused);
        for (code, block) in [
            (4551, Block::AppControl),
            (4580, Block::AppControl),
            (4582, Block::AppControl),
            (4583, Block::AppControl),
            (4556, Block::Harmful),
            (4557, Block::Harmful),
            (4558, Block::Harmful),
            (4559, Block::Unchecked),
            (4581, Block::Unchecked),
            (225, Block::Antivirus),
            (226, Block::Antivirus),
            (1260, Block::Policy),
            (577, Block::Signature),
        ] {
            assert_eq!(block_of(code), Some(block), "{code}");
            assert_eq!(
                not_run(code, || "x".into()),
                NotRun::Blocked(block),
                "{code}"
            );
        }
        for code in [0, 2, 5, 193, 740, 1155, 4550, 4552, 4560] {
            assert_eq!(block_of(code), None, "{code}");
            assert_eq!(
                not_run(code, || format!("os error {code}")),
                NotRun::Failed(format!("os error {code}"))
            );
        }
        let missing = std::io::Error::from(std::io::ErrorKind::NotFound);
        assert!(matches!(not_started(&missing), NotRun::Failed(_)));
        assert_eq!(blocked_start(&missing, "vodka.exe"), None);
        #[cfg(windows)]
        {
            let policy = std::io::Error::from_raw_os_error(4551);
            assert_eq!(not_started(&policy), NotRun::Blocked(Block::AppControl));
            assert!(
                blocked_start(&policy, "vodka.exe").is_some_and(|said| said.contains("vodka.exe"))
            );
            let cancelled = std::io::Error::from_raw_os_error(1223);
            assert_eq!(not_started(&cancelled), NotRun::Refused);
            assert_eq!(blocked_start(&cancelled, "vodka.exe"), None);
        }
    }

    #[test]
    fn a_block_is_told_in_plain_words_with_smart_app_control_only_when_it_is_on() {
        let sac = blocked(Block::AppControl, Some(SmartAppControl::On), "vodka.exe");
        assert!(sac.contains("Smart App Control stopped vodka.exe"), "{sac}");
        assert!(sac.contains("DVR does not change this setting"), "{sac}");
        for state in [
            None,
            Some(SmartAppControl::Off),
            Some(SmartAppControl::Evaluation),
        ] {
            let said = blocked(Block::AppControl, state, "vodka.exe");
            assert!(said.starts_with("Windows stopped vodka.exe"), "{said}");
            assert!(!said.contains("Smart App Control stopped"), "{said}");
        }
        for block in [
            Block::Harmful,
            Block::Unchecked,
            Block::Antivirus,
            Block::Policy,
            Block::Signature,
        ] {
            let said = blocked(block, Some(SmartAppControl::On), "larp.exe");
            assert!(said.contains("larp.exe"), "{said}");
            assert_eq!(said, blocked(block, None, "larp.exe"));
        }
        let antivirus = blocked(Block::Antivirus, None, "larp.exe");
        assert!(antivirus.contains("Protection history"), "{antivirus}");
        assert!(
            antivirus.contains("never adds antivirus exclusions"),
            "{antivirus}"
        );
        assert_eq!(
            antivirus_took(
                "Operation did not complete successfully because the file contains a virus or potentially unwanted software. (os error 225)",
                "larp.exe"
            ),
            Some(antivirus)
        );
        assert_eq!(
            antivirus_took("Access is denied. (os error 5)", "larp.exe"),
            None
        );
        assert!(NotRun::Refused.say("setup.exe").contains("answered No"));
        assert_eq!(
            NotRun::Failed("os error 2".into()).say("setup.exe"),
            "Could not start setup.exe: os error 2"
        );
    }

    #[test]
    fn smart_app_control_is_read_from_its_policy_state() {
        assert_eq!(smart_app_control_from(Some(0)), Some(SmartAppControl::Off));
        assert_eq!(smart_app_control_from(Some(1)), Some(SmartAppControl::On));
        assert_eq!(
            smart_app_control_from(Some(2)),
            Some(SmartAppControl::Evaluation)
        );
        assert_eq!(smart_app_control_from(Some(7)), None);
        assert_eq!(smart_app_control_from(None), None);
    }

    #[test]
    fn only_a_file_from_the_internet_counts_as_marked() {
        let browser = "[ZoneTransfer]\r\nZoneId=3\r\nReferrerUrl=https://github.com/\r\nHostUrl=https://release-assets.githubusercontent.com/x\r\n";
        assert_eq!(zone_id(browser), Some(3));
        assert!(marked(Some(browser)));
        assert!(marked(Some("[ZoneTransfer]\nZoneId=4\n")));
        assert!(marked(Some("[ZoneTransfer]\n zoneid = 3 \n")));
        assert!(!marked(Some("[ZoneTransfer]\nZoneId=2\n")));
        assert!(!marked(Some("[ZoneTransfer]\r\nZoneId=0\r\n")));
        assert!(marked(Some("[ZoneTransfer]\r\n")));
        assert!(marked(Some("")));
        assert!(!marked(None));
        let wide: Vec<u8> = [0xFF, 0xFE]
            .into_iter()
            .chain(
                "[ZoneTransfer]\r\nZoneId=3\r\n"
                    .encode_utf16()
                    .flat_map(u16::to_le_bytes),
            )
            .collect();
        assert_eq!(zone_id(&zone_text(&wide)), Some(3));
        let bom: Vec<u8> = [0xEF, 0xBB, 0xBF]
            .into_iter()
            .chain(*b"[ZoneTransfer]\nZoneId=1\n")
            .collect();
        assert_eq!(zone_id(&zone_text(&bom)), Some(1));
    }
}
