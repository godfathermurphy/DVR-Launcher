use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

pub(crate) const MAX_LINES: usize = 2000;

pub(crate) const HISTORY_KEEP: usize = 30;

pub(crate) fn write(
    workspace: &Path,
    slug: &str,
    stage: &str,
    lines: &[String],
    private: &[String],
    play: bool,
    history: bool,
) {
    let mut text = format!("== {} | {}\n", utc_now(), stage.trim());
    let start = lines.len().saturating_sub(MAX_LINES);
    for line in &lines[start..] {
        text.push_str(line);
        text.push('\n');
    }
    let text = crate::report::scrub(&text, private);
    let logs = workspace.join("logs");
    put(&logs, slug, &text);
    if play {
        put(&logs.join("play"), slug, &text);
    }
    if history {
        keep_in_history(&logs.join("history").join(file_name(slug)), stage, &text);
    }
}

fn keep_in_history(dir: &Path, stage: &str, text: &str) {
    let stamp = history_stamp(SystemTime::now());
    let stage: String = file_name(stage.trim())
        .chars()
        .take(40)
        .collect::<String>()
        .trim_matches('_')
        .to_ascii_lowercase();
    put(dir, &format!("{stamp}-{stage}"), text);
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut names: Vec<String> = entries
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .filter(|name| name.ends_with(".log"))
        .collect();
    names.sort();
    let extra = names.len().saturating_sub(HISTORY_KEEP);
    for name in &names[..extra] {
        let _ = std::fs::remove_file(dir.join(name));
    }
}

pub(crate) fn history_stamp(at: SystemTime) -> String {
    let secs = at.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let (days, rest) = (secs / 86_400, secs % 86_400);
    let (y, m, d) = civil_from_days(days as i64);
    format!(
        "{y:04}{m:02}{d:02}T{:02}{:02}{:02}Z",
        rest / 3600,
        rest / 60 % 60,
        rest % 60
    )
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

fn put(dir: &Path, slug: &str, text: &str) {
    if std::fs::create_dir_all(dir).is_err() {
        return;
    }
    let name = file_name(slug);
    let path = dir.join(format!("{name}.log"));
    let temporary = dir.join(format!("{name}.log.tmp"));
    if std::fs::write(&temporary, text)
        .and_then(|_| std::fs::rename(&temporary, &path))
        .is_err()
    {
        let _ = std::fs::remove_file(&temporary);
    }
}

pub(crate) fn file_name(slug: &str) -> String {
    slug.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

pub(crate) fn read_tail(workspace: &Path, slug: &str, count: usize) -> Option<Vec<String>> {
    let path = workspace
        .join("logs")
        .join(format!("{}.log", file_name(slug)));
    tail_of(&path, count)
}

pub(crate) fn read_play_tail(
    workspace: &Path,
    slug: &str,
    count: usize,
) -> Option<(u64, Vec<String>)> {
    let path = workspace
        .join("logs")
        .join("play")
        .join(format!("{}.log", file_name(slug)));
    let written = std::fs::metadata(&path)
        .and_then(|m| m.modified())
        .ok()?
        .duration_since(UNIX_EPOCH)
        .ok()?
        .as_secs();
    Some((written, tail_of(&path, count)?))
}

fn tail_of(path: &Path, count: usize) -> Option<Vec<String>> {
    let text = std::fs::read_to_string(path).ok()?;
    let lines: Vec<String> = text.lines().skip(1).map(str::to_owned).collect();
    let start = lines.len().saturating_sub(count);
    Some(lines[start..].to_vec())
}

fn utc_now() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let rem = secs % 86_400;
    let (year, month, day) = civil_from_days((secs / 86_400) as i64);
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02}:{:02} UTC",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utc_text_is_a_plain_date_and_time() {
        let text = utc_now();
        assert_eq!(text.len(), "2026-01-01 00:00:00 UTC".len(), "{text}");
        assert!(text.starts_with("20"), "{text}");
        assert!(text.ends_with(" UTC"));
    }

    #[test]
    fn the_tail_of_a_log_is_read_without_its_header() {
        let dir = std::env::temp_dir().join(format!("vil-job-tail-{}", std::process::id()));
        assert!(read_tail(&dir, "owner/x", 5).is_none(), "no log yet");
        let lines: Vec<String> = (0..10).map(|i| format!("line {i}")).collect();
        write(&dir, "owner/x", "Play", &lines, &[], true, false);
        let tail = read_tail(&dir, "owner/x", 3).unwrap();
        assert_eq!(tail, vec!["line 7", "line 8", "line 9"]);
        let (_, play) = read_play_tail(&dir, "owner/x", 3).unwrap();
        assert_eq!(play, tail);
        write(
            &dir,
            "owner/x",
            "Update",
            &["updated".to_string()],
            &[],
            false,
            false,
        );
        assert_eq!(read_tail(&dir, "owner/x", 3).unwrap(), vec!["updated"]);
        assert_eq!(read_play_tail(&dir, "owner/x", 3).unwrap().1, play);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn only_the_last_lines_are_kept_and_names_are_scrubbed() {
        let dir = std::env::temp_dir().join(format!("vil-job-log-{}", std::process::id()));
        let lines: Vec<String> = (0..MAX_LINES + 5).map(|i| format!("line {i}")).collect();
        write(&dir, "owner/x", "Install failed", &lines, &[], false, false);
        let text = std::fs::read_to_string(dir.join("logs").join("owner_x.log")).unwrap();
        assert!(text.starts_with("== "));
        assert!(text.contains("| Install failed"));
        assert!(!text.contains("line 4\n"));
        assert!(text.contains(&format!("line {}\n", MAX_LINES + 4)));
        assert_eq!(text.lines().count(), MAX_LINES + 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_game_folder_and_a_custom_install_folder_never_reach_the_log() {
        let dir = std::env::temp_dir().join(format!("vil-job-private-{}", std::process::id()));
        let chosen = [r"D:\VIL\Custom", r"F:\Cache", "", r"E:\Games\GTA\"].map(String::from);
        let private = crate::report::private_text(&dir, chosen);
        let lines = [
            r"Reading E:\Games\GTA\GTA5.exe",
            "Reading e:/games/gta/update/update.rpf",
            r"Built in D:\VIL\Custom\repos\owner_x",
            r"Shaders in F:\Cache\owner_x",
            "adapter 00:1A:2B:3C:4D:5E, user 76561198012345678 [U:1:52079950]",
            "commit 0123456789abcdef0123456789abcdef01234567 ok",
        ]
        .map(String::from);
        write(&dir, "owner/x", "Play", &lines, &private, true, false);
        let text = std::fs::read_to_string(dir.join("logs").join("owner_x.log")).unwrap();
        let lower = text.to_lowercase();
        for secret in [
            r"e:\games\gta",
            "e:/games/gta",
            r"d:\vil\custom",
            r"f:\cache",
            "00:1a:2b",
            "76561198012345678",
            "52079950",
        ] {
            assert!(!lower.contains(secret), "{secret} in {text}");
        }
        assert!(text.contains(r"Reading <private>\GTA5.exe"), "{text}");
        assert!(text.contains(r"<private>\repos\owner_x"), "{text}");
        assert!(text.contains("commit 0123456789abcdef0123456789abcdef01234567 ok"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn history_keeps_the_newest_logs() {
        let dir = std::env::temp_dir().join(format!("vil-job-log-history-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let history = dir.join("logs").join("history").join("owner_x");
        std::fs::create_dir_all(&history).unwrap();
        for n in 0..HISTORY_KEEP + 5 {
            std::fs::write(history.join(format!("19700101T0000{n:02}Z-old.log")), "old").unwrap();
        }
        write(
            &dir,
            "owner/x",
            "Install failed",
            &["boom".into()],
            &[],
            false,
            true,
        );
        let mut names: Vec<String> = std::fs::read_dir(&history)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        assert_eq!(names.len(), HISTORY_KEEP);
        assert!(names.last().unwrap().ends_with("-install_failed.log"));
        assert!(!names.contains(&"19700101T000000Z-old.log".to_string()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn history_stamps_sort_as_time() {
        let at = UNIX_EPOCH + std::time::Duration::from_secs(1_764_581_412);
        assert_eq!(history_stamp(at), "20251201T093012Z");
    }
}
