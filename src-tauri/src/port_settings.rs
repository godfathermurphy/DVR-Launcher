use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Adapter {
    Whiskey { root: PathBuf },
    Vodka { app: PathBuf, tequila: bool },
    Mandy { app: PathBuf },
}

pub(crate) fn adapter_for(exe: &Path) -> Option<Adapter> {
    if let Some(root) = crate::whiskey::root_of(exe) {
        return Some(Adapter::Whiskey { root });
    }
    let name = exe.file_name()?.to_string_lossy().to_ascii_lowercase();
    if name == "leonida.exe" {
        return Some(Adapter::Mandy {
            app: exe.parent()?.to_path_buf(),
        });
    }
    let tequila = match name.as_str() {
        "vodka.exe" | "vodka-continued.exe" => false,
        "tequila.exe" => true,
        _ => return None,
    };
    Some(Adapter::Vodka {
        app: exe.parent()?.to_path_buf(),
        tequila,
    })
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct View {
    pub launcher: &'static str,
    pub fields: Vec<crate::whiskey::FieldView>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Own {
    pub adapter: Adapter,
    pub path: PathBuf,
}

pub(crate) fn own(exe: &Path) -> Option<Own> {
    let adapter = adapter_for(exe)?;
    let path = match &adapter {
        Adapter::Whiskey { .. } => crate::whiskey::config_path()?,
        Adapter::Vodka { app, tequila } => crate::vodka_settings::config_path(app, *tequila)?,
        Adapter::Mandy { .. } => crate::mandy_settings::config_path(),
    };
    Some(Own { adapter, path })
}

fn keep(path: &Path, backup: &Path) -> std::io::Result<()> {
    if backup.exists() {
        return Ok(());
    }
    if let Some(dir) = backup.parent() {
        std::fs::create_dir_all(dir)?;
    }
    match std::fs::read(path) {
        Ok(bytes) => std::fs::write(backup, bytes),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => std::fs::write(backup, "{}"),
        Err(error) => Err(error),
    }
}

fn restore(path: &Path, backup: &Path) -> std::io::Result<bool> {
    if !backup.is_file() {
        return Ok(false);
    }
    std::fs::copy(backup, path)?;
    std::fs::remove_file(backup)?;
    Ok(true)
}

impl Own {
    pub(crate) fn launcher(&self) -> &'static str {
        match self.adapter {
            Adapter::Whiskey { .. } => crate::whiskey::LAUNCHER_NAME,
            Adapter::Vodka { tequila: false, .. } => "Vodka",
            Adapter::Vodka { tequila: true, .. } => "Tequila",
            Adapter::Mandy { .. } => "Mandy",
        }
    }

    pub(crate) fn view(&self) -> View {
        View {
            launcher: self.launcher(),
            fields: match &self.adapter {
                Adapter::Whiskey { root } => {
                    crate::whiskey::known_fields(root, crate::whiskey::view(&self.path))
                }
                Adapter::Vodka { app, tequila } => {
                    let mut fields = crate::vodka_settings::view(
                        &self.path,
                        *tequila,
                        crate::vodka_settings::rain_fix_by_default(app),
                    );
                    fields.retain(|f| crate::vodka_settings::shown_for(app, *tequila, f.key));
                    fields
                }
                Adapter::Mandy { .. } => crate::mandy_settings::view(&self.path),
            },
        }
    }

    pub(crate) fn save(&self, key: &str, value: &str) -> Result<(), String> {
        match &self.adapter {
            Adapter::Whiskey { .. } => crate::whiskey::save(&self.path, key, value),
            Adapter::Vodka { tequila, .. } => {
                crate::vodka_settings::save(&self.path, *tequila, key, value)
            }
            Adapter::Mandy { .. } => crate::mandy_settings::save(&self.path, key, value),
        }
    }

    pub(crate) fn seed(&self, series_s: bool, skip_intro: bool) {
        if self.path.exists() {
            return;
        }
        let _ = match &self.adapter {
            Adapter::Whiskey { .. } => self
                .save("console", if series_s { "series-s" } else { "series-x" })
                .and_then(|()| self.save("skip_intro", if skip_intro { "on" } else { "off" })),
            Adapter::Vodka { tequila, .. } => {
                crate::vodka_settings::seed(&self.path, *tequila, series_s, skip_intro)
            }
            Adapter::Mandy { .. } => crate::mandy_settings::seed(&self.path, series_s, skip_intro),
        };
    }

    pub(crate) fn launch(&self, game_dir: &Path, vram_gb: Option<f64>) -> crate::whiskey::Launch {
        match &self.adapter {
            Adapter::Whiskey { root } => {
                crate::whiskey::launch(&crate::whiskey::read(&self.path), root, game_dir)
            }
            Adapter::Vodka { app, tequila } => {
                let host = crate::vodka_settings::Host::this(vram_gb);
                crate::vodka_settings::launch(&self.path, *tequila, app, game_dir, &host)
            }
            Adapter::Mandy { app } => {
                crate::mandy_settings::launch(&self.path, app, &crate::dvr_kits::root())
            }
        }
    }

    pub(crate) fn follows_own_table(&self) -> bool {
        matches!(self.adapter, Adapter::Whiskey { .. })
    }

    pub(crate) fn recommended(
        &self,
        m: &crate::whiskey::Machine,
    ) -> Vec<(&'static str, String, String)> {
        match &self.adapter {
            Adapter::Whiskey { .. } => crate::whiskey::recommended_changes(&self.path, m),
            Adapter::Vodka { .. } | Adapter::Mandy { .. } => Vec::new(),
        }
    }

    pub(crate) fn tuning(
        &self,
        m: &crate::whiskey::Machine,
    ) -> Vec<(&'static str, String, String)> {
        match &self.adapter {
            Adapter::Whiskey { .. } => crate::whiskey::tuning_changes(&self.path, m),
            Adapter::Vodka { .. } | Adapter::Mandy { .. } => Vec::new(),
        }
    }

    pub(crate) fn tune_value(&self, key: &str) -> Option<String> {
        match &self.adapter {
            Adapter::Whiskey { .. } => {
                crate::whiskey::tune_value(key, &crate::whiskey::read(&self.path))
            }
            Adapter::Vodka { tequila, .. } => {
                crate::vodka_settings::tune_value(&self.path, *tequila, key)
            }
            Adapter::Mandy { .. } => None,
        }
    }

    pub(crate) fn owns(&self, key: &str) -> bool {
        match self.adapter {
            Adapter::Whiskey { .. } => crate::whiskey::tune_field(key).is_some(),
            Adapter::Vodka { .. } => key == "resolution",
            Adapter::Mandy { .. } => false,
        }
    }

    pub(crate) fn field_choices(&self, key: &str) -> Option<&'static [&'static str]> {
        const SWITCH: &[&str] = &[];
        match self.adapter {
            Adapter::Whiskey { .. } => crate::whiskey::FIELDS
                .iter()
                .find(|f| f.key == key)
                .map(|f| f.choices),
            Adapter::Vodka { tequila, .. } => crate::vodka_settings::fields(tequila)
                .find(|f| f.key == key)
                .map(|f| match f.kind {
                    crate::vodka_settings::Kind::Switch => SWITCH,
                    crate::vodka_settings::Kind::Choice(c)
                    | crate::vodka_settings::Kind::Number(c)
                    | crate::vodka_settings::Kind::Maybe(c) => c,
                }),
            Adapter::Mandy { .. } => crate::mandy_settings::FIELDS
                .iter()
                .find(|f| f.key == key)
                .map(|f| f.choices),
        }
    }

    pub(crate) fn tuned_to(&self, key: &str, value: &str) -> Option<(&'static str, String)> {
        match self.adapter {
            Adapter::Whiskey { .. } => crate::whiskey::tuned_to(key, value),
            Adapter::Vodka { .. } => crate::vodka_settings::tuned_to(key, value),
            Adapter::Mandy { .. } => None,
        }
    }

    pub(crate) fn series_s(&self) -> Option<bool> {
        self.view()
            .fields
            .iter()
            .find(|f| f.key == "console")
            .map(|f| f.value == "series-s")
    }

    pub(crate) fn console_change(&self, series_s: bool) -> Option<(&'static str, String)> {
        (self.series_s() != Some(series_s)).then(|| {
            (
                "console",
                if series_s { "series-s" } else { "series-x" }.to_owned(),
            )
        })
    }

    fn backup(&self) -> PathBuf {
        match self.adapter {
            Adapter::Whiskey { .. } => crate::whiskey::backup_path(&self.path),
            Adapter::Vodka { .. } => crate::vodka_settings::backup_path(&self.path),
            Adapter::Mandy { .. } => crate::mandy_settings::backup_path(&self.path),
        }
    }

    pub(crate) fn has_backup(&self) -> bool {
        self.backup().is_file()
    }

    pub(crate) fn keep_backup(&self) -> std::io::Result<()> {
        keep(&self.path, &self.backup())
    }

    pub(crate) fn restore_backup(&self) -> std::io::Result<bool> {
        restore(&self.path, &self.backup())
    }
}

#[cfg(test)]
#[test]
fn a_port_with_its_own_launcher_gets_its_adapter() {
    let root = std::env::temp_dir().join(format!("dvr-port-settings-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let larp = root.join("bin").join("larp.exe");
    std::fs::create_dir_all(larp.parent().unwrap()).unwrap();
    std::fs::write(&larp, b"MZ").unwrap();
    assert_eq!(adapter_for(&larp), None);
    std::fs::write(root.join(crate::whiskey::LAUNCHER), b"MZ").unwrap();
    assert_eq!(
        adapter_for(&larp),
        Some(Adapter::Whiskey { root: root.clone() })
    );
    assert_eq!(
        adapter_for(&root.join("vodka.exe")),
        Some(Adapter::Vodka {
            app: root.clone(),
            tequila: false
        })
    );
    assert_eq!(
        adapter_for(&root.join("tequila.exe")),
        Some(Adapter::Vodka {
            app: root.clone(),
            tequila: true
        })
    );
    assert_eq!(adapter_for(&root.join("victory.exe")), None);
    assert_eq!(
        adapter_for(&root.join("leonida.exe")),
        Some(Adapter::Mandy { app: root.clone() })
    );
    let whiskey = Own {
        adapter: Adapter::Whiskey { root: root.clone() },
        path: root.join("whiskey-config.json"),
    };
    assert_eq!(whiskey.field_choices("skip_intro"), Some(&[][..]));
    assert!(whiskey
        .field_choices("fps_cap")
        .is_some_and(|c| c.contains(&"Uncap")));
    assert_eq!(whiskey.field_choices("unlock_dlc"), None);
    let tequila = Own {
        adapter: Adapter::Vodka {
            app: root.clone(),
            tequila: true,
        },
        path: root.join("launcher-config.json"),
    };
    assert!(tequila
        .field_choices("card_budget")
        .is_some_and(|c| c.contains(&"auto")));
    assert_eq!(tequila.field_choices("rain_fix"), None);
    assert_eq!(tequila.field_choices("ultimate_edition"), None);
    let path = root.join("own.json");
    std::fs::write(&path, "{\"a\":1}").unwrap();
    let backup = root.join("own.before.json");
    keep(&path, &backup).unwrap();
    std::fs::write(&path, "{\"a\":2}").unwrap();
    keep(&path, &backup).unwrap();
    assert!(restore(&path, &backup).unwrap());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "{\"a\":1}");
    assert!(!restore(&path, &backup).unwrap());
    let _ = std::fs::remove_dir_all(&root);
}
