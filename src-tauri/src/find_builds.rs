use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum How {
    Remote,
    Name,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Skip {
    Installed,
    Duplicate,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Found {
    pub folder: String,
    pub repo: String,
    pub name: String,
    pub how: How,
    pub checkout: bool,
    pub program: Option<String>,
    pub skip: Option<Skip>,
}

pub(crate) struct Candidate<'a> {
    pub repo: &'a str,
    pub name: &'a str,
    pub mirror: Option<&'a str>,
}

const RUNTIMES: [&str; 11] = [
    "victory",
    "larp",
    "darner",
    "revictory",
    "vesper",
    "vodka",
    "tequila",
    "valhalla",
    "jaxe",
    "sixmoon",
    "leonida",
];

const SKIP_DIRS: [&str; 8] = [
    ".git",
    "deps",
    "build",
    "incremental",
    ".fingerprint",
    "examples",
    "node_modules",
    "src",
];

pub(crate) fn normalize_remote(url: &str) -> Option<String> {
    let mut s = url.trim().trim_start_matches("git+").to_owned();
    for scheme in ["https://", "http://", "ssh://", "git://"] {
        if let Some(rest) = s.strip_prefix(scheme) {
            s = rest.to_owned();
            break;
        }
    }
    if let Some((_, rest)) = s.split_once('@') {
        s = rest.to_owned();
    }
    if !s.contains('/') {
        return None;
    }
    if let Some((host, path)) = s.split_once(':') {
        if !host.contains('/') && !path.starts_with("//") {
            let path = match path.split_once('/') {
                Some((port, rest)) if port.bytes().all(|b| b.is_ascii_digit()) => rest,
                _ => path,
            };
            s = format!("{host}/{path}");
        }
    }
    let s = s.trim_end_matches('/');
    let s = s.strip_suffix(".git").unwrap_or(s).trim_end_matches('/');
    let parts: Vec<&str> = s.split('/').filter(|p| !p.is_empty()).collect();
    let full = match parts.as_slice() {
        [owner, name] if !owner.contains('.') => format!("github.com/{owner}/{name}"),
        [_, _, _, ..] => parts.join("/"),
        _ => return None,
    };
    Some(full.to_lowercase())
}

pub(crate) fn name_key(name: &str) -> String {
    let mut s = name.trim().to_lowercase();
    loop {
        let before = s.len();
        for end in [
            "-main", "-master", "-release", "-dl", "_main", "_master", "_release",
        ] {
            if let Some(rest) = s.strip_suffix(end) {
                s = rest.to_owned();
            }
        }
        if let Some(at) = s.rfind(['-', '_', ' ']) {
            let tail = &s[at + 1..];
            let digits = tail.strip_prefix('v').unwrap_or(tail);
            if !digits.is_empty()
                && digits.starts_with(|c: char| c.is_ascii_digit())
                && digits.chars().all(|c| c.is_ascii_digit() || c == '.')
            {
                s.truncate(at);
            }
        }
        if s.len() == before {
            break;
        }
    }
    s.chars().filter(|c| c.is_ascii_alphanumeric()).collect()
}

pub(crate) fn match_remote<'a>(
    remote: &str,
    list: &'a [Candidate<'a>],
) -> Option<&'a Candidate<'a>> {
    let remote = normalize_remote(remote)?;
    let same = |link: &str| normalize_remote(link).as_deref() == Some(remote.as_str());
    list.iter().find(|c| same(c.repo)).or_else(|| {
        list.iter().find(|c| {
            c.mirror.is_some_and(same)
                || crate::release::home(c.repo).is_some_and(|home| same(&home))
        })
    })
}

pub(crate) fn match_name<'a>(folder: &str, list: &'a [Candidate<'a>]) -> Option<&'a Candidate<'a>> {
    let key = name_key(folder);
    if key.len() < 3 {
        return None;
    }
    list.iter().find(|c| {
        let repo_name = c
            .repo
            .trim_end_matches('/')
            .rsplit('/')
            .next()
            .unwrap_or(c.repo);
        name_key(repo_name) == key || name_key(c.name) == key
    })
}

pub(crate) fn origin_remote(dir: &Path) -> Option<String> {
    let text = std::fs::read_to_string(dir.join(".git").join("config")).ok()?;
    let mut inside = false;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            inside = line.replace(' ', "") == "[remote\"origin\"]";
            continue;
        }
        if inside {
            if let Some((key, value)) = line.split_once('=') {
                if key.trim() == "url" {
                    return Some(value.trim().to_owned());
                }
            }
        }
    }
    None
}

pub(crate) fn find_program(dir: &Path, prefer: &str) -> Option<PathBuf> {
    let mut found: Vec<(usize, usize, PathBuf)> = Vec::new();
    let own = name_key(prefer);
    walk(dir, 0, &mut |path, depth| {
        let stem = path.file_stem()?.to_string_lossy().to_lowercase();
        let windows_exe = path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("exe"));
        if !windows_exe && (cfg!(windows) || path.extension().is_some()) {
            return None;
        }
        let rank = if !own.is_empty() && name_key(&stem) == own {
            0
        } else if RUNTIMES.contains(&stem.as_str()) {
            1
        } else {
            return None;
        };
        found.push((rank, depth, path.to_owned()));
        None::<()>
    });
    found.sort();
    found.into_iter().next().map(|(_, _, path)| path)
}

fn walk(dir: &Path, depth: usize, on_file: &mut dyn FnMut(&Path, usize) -> Option<()>) {
    if depth > 4 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            let name = entry.file_name().to_string_lossy().to_lowercase();
            if !SKIP_DIRS.contains(&name.as_str()) {
                walk(&path, depth + 1, on_file);
            }
        } else if kind.is_file() {
            on_file(&path, depth);
        }
    }
}

fn folders(root: &Path) -> Vec<PathBuf> {
    let children = |dir: &Path| -> Vec<PathBuf> {
        let mut out: Vec<PathBuf> = std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
            .filter(|e| !e.file_name().to_string_lossy().starts_with('.'))
            .map(|e| e.path())
            .collect();
        out.sort();
        out
    };
    let mut out = vec![root.to_owned()];
    for child in children(root) {
        out.push(child.clone());
        out.extend(children(&child));
    }
    out
}

pub(crate) fn identify(folder: &Path, list: &[Candidate]) -> Option<Found> {
    let name = folder.file_name()?.to_string_lossy().into_owned();
    if folder.join(".git").exists() {
        let c = match_remote(&origin_remote(folder)?, list)?;
        let own = c.repo.rsplit('/').next().unwrap_or(c.repo);
        return Some(Found {
            folder: folder.display().to_string(),
            repo: c.repo.to_owned(),
            name: c.name.to_owned(),
            how: How::Remote,
            checkout: true,
            program: find_program(folder, own).map(|p| p.display().to_string()),
            skip: None,
        });
    }
    let c = match_name(&name, list)?;
    let own = c.repo.rsplit('/').next().unwrap_or(c.repo);
    let program = find_program(folder, own)?;
    Some(Found {
        folder: folder.display().to_string(),
        repo: c.repo.to_owned(),
        name: c.name.to_owned(),
        how: How::Name,
        checkout: false,
        program: Some(program.display().to_string()),
        skip: None,
    })
}

pub(crate) fn scan(
    root: &Path,
    list: &[Candidate],
    installed: &dyn Fn(&str) -> bool,
) -> Vec<Found> {
    let mut out: Vec<Found> = Vec::new();
    let mut claimed: Vec<PathBuf> = Vec::new();
    for folder in folders(root) {
        if claimed.iter().any(|c| folder.starts_with(c)) {
            continue;
        }
        if let Some(found) = identify(&folder, list) {
            claimed.push(folder);
            out.push(found);
        }
    }
    out.sort_by_key(|f| f.how != How::Remote);
    let mut seen: Vec<String> = Vec::new();
    for f in &mut out {
        let key = f.repo.to_lowercase();
        f.skip = if installed(&f.repo) {
            Some(Skip::Installed)
        } else if seen.contains(&key) {
            Some(Skip::Duplicate)
        } else {
            None
        };
        seen.push(key);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list() -> Vec<Candidate<'static>> {
        vec![
            Candidate {
                repo: "https://git.gtahub.st/recklessfish/CNF-Larp",
                name: "CNF",
                mirror: None,
            },
            Candidate {
                repo: "larpcity/larp",
                name: "larpcity",
                mirror: None,
            },
            Candidate {
                repo: "https://git.larpcity.xyz/larpcity/larp",
                name: "lab-cnf",
                mirror: None,
            },
            Candidate {
                repo: "DoubleGhosty/cool_fox",
                name: "cgbj",
                mirror: None,
            },
            Candidate {
                repo: "skuza-oss/vodka",
                name: "vodka",
                mirror: None,
            },
            Candidate {
                repo: "Gone/VIctory-Fork",
                name: "Fork",
                mirror: Some("https://git.gtahub.st/mirror/VIctory-Fork.git"),
            },
        ]
    }

    #[test]
    fn remotes_are_the_same_project_however_they_are_written() {
        let n = |s| normalize_remote(s);
        assert_eq!(
            n("larpcity/larp").as_deref(),
            Some("github.com/larpcity/larp")
        );
        for same in [
            "https://github.com/LarpCity/larp.git",
            "https://github.com/larpcity/larp/",
            "git@github.com:larpcity/larp.git",
            "ssh://git@github.com/larpcity/larp",
            "http://github.com/larpcity/larp",
            "git+https://github.com/larpcity/larp.git",
        ] {
            assert_eq!(
                n(same).as_deref(),
                Some("github.com/larpcity/larp"),
                "{same}"
            );
        }
        assert_eq!(
            n("https://git.gtahub.st/recklessfish/CNF-Larp").as_deref(),
            Some("git.gtahub.st/recklessfish/cnf-larp")
        );
        assert_eq!(
            n("ssh://git@host:2222/o/p.git").as_deref(),
            Some("host/o/p")
        );
        assert_eq!(n("not a remote"), None);
        assert_eq!(n("C:\\\\repos\\\\larp"), None);

        let l = list();
        let name = |r: &str| match_remote(r, &l).map(|c| c.name);
        assert_eq!(
            name("https://git.gtahub.st/recklessfish/CNF-Larp.git"),
            Some("CNF")
        );
        assert_eq!(name("git@github.com:LARPCITY/larp.git"), Some("larpcity"));
        assert_eq!(
            name("https://git.larpcity.xyz/larpcity/larp"),
            Some("lab-cnf")
        );
        let alone = &l[..l.iter().position(|c| c.name == "lab-cnf").unwrap()];
        assert_eq!(
            match_remote("https://git.larpcity.xyz/larpcity/larp", alone).map(|c| c.name),
            Some("larpcity")
        );
        assert_eq!(name("https://gitlab.com/larpcity/larp"), None);
        assert_eq!(
            name("https://git.gtahub.st/mirror/victory-fork"),
            Some("Fork")
        );
    }

    #[test]
    fn folder_names_lose_their_branch_release_and_version_endings() {
        assert_eq!(name_key("cool_fox-main"), "coolfox");
        assert_eq!(name_key("larp-v1.2.3"), "larp");
        assert_eq!(name_key("CNF-Larp-release"), "cnflarp");
        assert_eq!(name_key("vodka-dl"), "vodka");
        assert_eq!(name_key("larp_1.0-master"), "larp");
        assert_eq!(name_key("GTA6 Build"), "gta6build");
        let l = list();
        let name = |f: &str| match_name(f, &l).map(|c| c.name);
        assert_eq!(name("cool_fox-main"), Some("cgbj"));
        assert_eq!(name("vodka"), Some("vodka"));
        assert_eq!(name("CNF-Larp-release"), Some("CNF"));
        assert_eq!(name("larp-v1.2.3"), Some("larpcity"));
        assert_eq!(name("GTA6 exe"), None);
        assert_eq!(name("BuildInstall"), None);
        assert_eq!(name("v1"), None);
    }

    #[test]
    #[ignore]
    fn scan_a_real_folder() {
        let Some(dir) = std::env::var_os("VIL_FIND_DIR") else {
            return;
        };
        for f in scan(Path::new(&dir), &list(), &|_| false) {
            println!(
                "{:?} {} -> {} ({:?}, checkout {}, skip {:?}) program {:?}",
                f.how, f.folder, f.name, f.repo, f.checkout, f.skip, f.program
            );
        }
    }

    #[test]
    fn tequila_is_a_runtime_and_its_launcher_is_not() {
        let root = std::env::temp_dir().join(format!("dvr-find-tequila-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let exe = crate::platform::exe_name;
        for name in ["tequila-launcher", "tequila"] {
            let path = root.join(exe(name));
            std::fs::write(&path, "MZ").unwrap();
            crate::platform::make_executable(&path);
        }
        assert_eq!(
            find_program(&root, "Tequila"),
            Some(root.join(exe("tequila")))
        );
        assert_eq!(
            find_program(&root, "some-other-name"),
            Some(root.join(exe("tequila")))
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_scan_finds_checkouts_by_remote_and_releases_by_name_with_a_program() {
        let root = std::env::temp_dir().join(format!("vilauncher-find-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let exe = crate::platform::exe_name;
        let file = |rel: &str, text: &str| {
            let path = root.join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, text).unwrap();
            crate::platform::make_executable(&path);
        };
        file("CNF-Larp/.git/config", "[core]\n\tbare = false\n[remote \"origin\"]\n\turl = https://git.gtahub.st/recklessfish/CNF-Larp\n\tfetch = +refs/heads/*:refs/remotes/origin/*\n");
        file(&format!("CNF-Larp/target/release/{}", exe("larp")), "MZ");
        file(
            &format!("CNF-Larp/target/release/deps/{}", exe("larp")),
            "MZ",
        );
        file("CNF-Larp/target/release/larp.pdb", "symbols");
        file("CNF-Larp/target/release/larp.d", "deps");
        file(&format!("CNF-Larp-release/bin/{}", exe("larp")), "MZ");
        file(&format!("vodka/{}", exe("vodka-launcher")), "MZ");
        file(&format!("vodka/{}", exe("vodka")), "MZ");
        file(&format!("old/larp-v1.2.3/Larp/bin/{}", exe("larp")), "MZ");
        file("vodka-dl/readme.txt", "nothing built");
        file(
            "Fork/.git/config",
            "[remote \"origin\"]\n\turl = https://github.com/someone/larp.git\n",
        );
        file(&format!("Fork/target/release/{}", exe("larp")), "MZ");

        let l = list();
        let found = scan(&root, &l, &|repo| repo == "skuza-oss/vodka");
        let line = |f: &Found| {
            let folder = Path::new(&f.folder)
                .strip_prefix(&root)
                .unwrap()
                .display()
                .to_string()
                .replace('\\', "/");
            (folder, f.name.clone(), f.how, f.checkout, f.skip)
        };
        let lines: Vec<_> = found.iter().map(line).collect();
        assert_eq!(
            lines,
            vec![
                ("CNF-Larp".into(), "CNF".into(), How::Remote, true, None),
                (
                    "CNF-Larp-release".into(),
                    "CNF".into(),
                    How::Name,
                    false,
                    Some(Skip::Duplicate)
                ),
                (
                    "old/larp-v1.2.3".into(),
                    "larpcity".into(),
                    How::Name,
                    false,
                    None
                ),
                (
                    "vodka".into(),
                    "vodka".into(),
                    How::Name,
                    false,
                    Some(Skip::Installed)
                ),
            ]
        );
        let program = |i: usize| found[i].program.clone().unwrap().replace('\\', "/");
        assert!(program(0).ends_with(&format!("CNF-Larp/target/release/{}", exe("larp"))));
        assert!(program(3).ends_with(&format!("vodka/{}", exe("vodka"))));
        let _ = std::fs::remove_dir_all(&root);
    }
}
