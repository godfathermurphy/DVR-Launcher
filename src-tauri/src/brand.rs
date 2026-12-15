pub const NAME: &str = "DVR Launcher";
pub const TEAM: &str = msg_str!("DVR (Drunk Vibes)");
pub const SITE: &str = "https://github.com/godfathermurphy/DVR-Launcher";
pub const SITE_LABEL: &str = "github.com/godfathermurphy/DVR-Launcher";
pub const SUPPORT: &str = "https://github.com/godfathermurphy/DVR-Launcher";
pub const SUPPORT_LABEL: &str = "github.com/godfathermurphy/DVR-Launcher";
pub const REPOSITORY: &str = "godfathermurphy/DVR-Launcher";
pub const SOURCE_URL: &str = "https://github.com/godfathermurphy/DVR-Launcher";
#[cfg(windows)]
pub const RELEASE_ASSET: &str = "DVR-Launcher.exe";
#[cfg(target_os = "macos")]
pub const RELEASE_ASSET: &str = "DVR-Launcher-macos.app.tar.gz";
#[cfg(all(unix, not(target_os = "macos")))]
pub const RELEASE_ASSET: &str = "DVR-Launcher.AppImage";

pub const ACTIVITY_BUILDS: &str = "https://activity.wtf/api/v1/builds";
pub const ACTIVITY_FEED: &str = "https://activity.wtf/api/v1/activity";
pub const ACTIVITY_NAME: &str = "actiVIty";

pub fn activity_key() -> Option<String> {
    std::env::var("VILAUNCHER_ACTIVITY_KEY")
        .ok()
        .or_else(|| option_env!("VILAUNCHER_ACTIVITY_KEY").map(str::to_owned))
        .map(|key| key.trim().to_owned())
        .filter(|key| !key.is_empty())
}

pub const PROJECT_SOURCES: &[(&str, &str)] = &[
    ("VIPortLive", "https://viportlive.com/api/launcher"),
    ("PortWatch", "https://portwatch-vi.xyz/data/tracker.json"),
];

pub const DISCORD_APP_ID: &str = match option_env!("DVR_DISCORD_APP_ID") {
    Some(id) => id,
    None => "1445160676522856458",
};

pub const DISCORD_LAUNCHER_ID: &str = "1581343712863326261";

pub const DISCORD_BADGE: &str =
    "https://raw.githubusercontent.com/godfathermurphy/DVR-Launcher/main/public/logo.png";

pub const FOLDER: &str = "DVR Launcher";
pub const PREDECESSORS: &[(&str, &str)] = &[
    ("VILauncher", "VILauncher"),
    ("VILauncher", "VI Launcher"),
    ("Mandyhub", "Mandyhub"),
];

pub fn local_base() -> std::path::PathBuf {
    #[cfg(windows)]
    {
        std::env::var_os("LOCALAPPDATA")
            .map(Into::into)
            .unwrap_or_else(data_base)
    }
    #[cfg(not(windows))]
    {
        data_base()
    }
}

pub fn roaming_base() -> std::path::PathBuf {
    #[cfg(windows)]
    {
        std::env::var_os("APPDATA")
            .map(Into::into)
            .unwrap_or_else(data_base)
    }
    #[cfg(not(windows))]
    {
        data_base()
    }
}

fn data_base() -> std::path::PathBuf {
    let home = std::env::var_os("HOME").map(std::path::PathBuf::from);
    if cfg!(target_os = "macos") {
        return home
            .map(|h| h.join("Library").join("Application Support"))
            .unwrap_or_else(|| ".".into());
    }
    std::env::var_os("XDG_DATA_HOME")
        .map(Into::into)
        .or_else(|| home.map(|h| h.join(".local").join("share")))
        .unwrap_or_else(|| ".".into())
}

pub fn private_temp() -> std::path::PathBuf {
    if cfg!(windows) {
        return std::env::temp_dir();
    }
    let home = std::env::var_os("HOME").map(std::path::PathBuf::from);
    let base = if cfg!(target_os = "macos") {
        home.map(|h| h.join("Library").join("Caches"))
    } else {
        std::env::var_os("XDG_CACHE_HOME")
            .map(std::path::PathBuf::from)
            .filter(|dir| dir.is_absolute())
            .or_else(|| home.map(|h| h.join(".cache")))
    };
    base.unwrap_or_else(local_base).join(FOLDER)
}

pub const USER_AGENT: &str = concat!("DVRLauncher/", env!("CARGO_PKG_VERSION"));

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scratch_files_stay_in_a_folder_only_this_account_owns() {
        let dir = private_temp();
        if cfg!(windows) {
            assert_eq!(dir, std::env::temp_dir());
        } else {
            assert!(dir.ends_with(FOLDER), "{}", dir.display());
            assert!(!dir.starts_with("/tmp"), "{}", dir.display());
        }
    }

    #[test]
    fn the_settings_and_projects_folders_are_under_one_data_folder() {
        if cfg!(windows) {
            return;
        }
        assert_eq!(local_base(), roaming_base());
        if cfg!(target_os = "macos") {
            assert!(local_base().ends_with("Library/Application Support"));
        }
    }

    #[test]
    fn the_release_asset_matches_the_system() {
        if cfg!(windows) {
            assert_eq!(RELEASE_ASSET, "DVR-Launcher.exe");
        }
        if cfg!(target_os = "macos") {
            assert!(RELEASE_ASSET.ends_with(".app.tar.gz"));
        }
    }
}
