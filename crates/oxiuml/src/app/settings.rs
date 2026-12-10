use std::{
    fs, io,
    path::{Path, PathBuf},
};

use directories::ProjectDirs;
use serde::{Serialize, de::DeserializeOwned};

use crate::i18n::Lang;

#[derive(Debug, PartialEq, Serialize)]
pub(super) struct Settings {
    pub lang: Lang,
    pub code_split_position: f32,
    pub program_size: [f32; 2],
    pub program_location: [f32; 2],
    pub start_maximized: bool,
    pub recent_files: Vec<PathBuf>,
    pub open_file_home: Option<PathBuf>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            lang: Lang::default(),
            code_split_position: 300.0,
            program_size: [960.0, 750.0],
            program_location: [5.0, 5.0],
            start_maximized: false,
            recent_files: Vec::new(),
            open_file_home: None,
        }
    }
}

impl Settings {
    pub fn path() -> Option<PathBuf> {
        Some(
            ProjectDirs::from("com", "oxiuml", "oxiuml")?
                .config_dir()
                .join("settings.toml"),
        )
    }

    pub fn load(path: &Path) -> Self {
        let mut fields: toml::Table = fs::read_to_string(path)
            .ok()
            .and_then(|source| toml::from_str(&source).ok())
            .unwrap_or_default();
        let defaults = Self::default();
        let mut settings = Self {
            lang: field(&mut fields, "lang").unwrap_or_default(),
            code_split_position: field(&mut fields, "code_split_position")
                .unwrap_or(defaults.code_split_position),
            program_size: field(&mut fields, "program_size").unwrap_or(defaults.program_size),
            program_location: field(&mut fields, "program_location")
                .unwrap_or(defaults.program_location),
            start_maximized: field(&mut fields, "start_maximized").unwrap_or_default(),
            recent_files: field(&mut fields, "recent_files").unwrap_or_default(),
            open_file_home: field(&mut fields, "open_file_home"),
        };
        if !settings.code_split_position.is_finite() || settings.code_split_position < 0.0 {
            settings.code_split_position = Self::default().code_split_position;
        }
        if !settings
            .program_size
            .iter()
            .all(|v| v.is_finite() && *v > 0.0)
        {
            settings.program_size = Self::default().program_size;
        }
        if !settings.program_location.iter().all(|v| v.is_finite()) {
            settings.program_location = Self::default().program_location;
        }
        settings.recent_files.truncate(10);
        settings
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let text = toml::to_string_pretty(self).map_err(io::Error::other)?;
        super::files::replace(path, text.as_bytes())
    }

    pub fn record_open(&mut self, path: PathBuf) {
        self.recent_files.retain(|old| old != &path);
        self.open_file_home = path.parent().map(Path::to_owned);
        self.recent_files.insert(0, path);
        self.recent_files.truncate(10);
    }
}

fn field<T: DeserializeOwned>(fields: &mut toml::Table, key: &str) -> Option<T> {
    fields.remove(key)?.try_into().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ox13_invalid_language_preserves_other_settings() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("settings.toml");
        fs::write(
            &path,
            r#"lang = "fr"
recent_files = ["한글.mmd"]
program_size = [1024.0, 768.0]
program_location = [20.0, 40.0]
start_maximized = true
"#,
        )?;
        let expected = Settings {
            lang: Lang::En,
            recent_files: vec![PathBuf::from("한글.mmd")],
            program_size: [1024.0, 768.0],
            program_location: [20.0, 40.0],
            start_maximized: true,
            ..Settings::default()
        };
        assert_eq!(Settings::load(&path), expected);
        Ok(())
    }

    #[test]
    fn settings_round_trip_with_unicode_path_and_collapsed_editor() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("config").join("settings.toml");
        let mut settings = Settings {
            lang: Lang::Ko,
            code_split_position: 0.0,
            ..Settings::default()
        };
        for i in 0..11 {
            settings.record_open(dir.path().join(format!("한글{i}.mmd")));
        }
        settings.save(&path)?;
        assert_eq!(Settings::load(&path), settings);
        assert_eq!(settings.recent_files.len(), 10);
        assert!(fs::read_to_string(path)?.contains("lang = \"ko\""));
        Ok(())
    }
}
