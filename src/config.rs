use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

pub const APP_NAME: &str = "Ye IDE";
pub const APP_NAME_ZH: &str = "野IDE";
pub const DEFAULT_SKETCH_NAME: &str = "YeSketch";

/// Data folder name after the Wild → Ye rename.
const DATA_DIR_NAME: &str = "YeIDE";
/// Data folder name used by releases before the rename; kept so existing
/// installations keep their settings, sketch and Arduino CLI.
const LEGACY_DIR_NAME: &str = "WildIDE";

pub const DEFAULT_CODE: &str = r#"// Ye IDE · 野IDE
// 选择开发板和串口，然后点击「编译」或「上传」。

void setup() {
  Serial.begin(115200);
  pinMode(LED_BUILTIN, OUTPUT);
  Serial.println("Hello, Ye IDE!");
}

void loop() {
  digitalWrite(LED_BUILTIN, HIGH);
  delay(500);
  digitalWrite(LED_BUILTIN, LOW);
  delay(500);
}
"#;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeChoice {
    #[default]
    Dark,
    Light,
}

impl ThemeChoice {
    pub fn label(self) -> &'static str {
        match self {
            Self::Dark => "深色",
            Self::Light => "浅色",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Fully qualified board name, e.g. esp32:esp32:esp32.
    pub board: String,
    /// Serial port name, e.g. COM3.
    pub port: String,
    pub baud: u32,
    /// Absolute path to the .ino file.
    pub sketch: String,
    /// Optional user supplied Arduino CLI path.
    pub cli_path: String,
    pub font_size: f32,
    pub theme: ThemeChoice,
    pub auto_scroll: bool,
    /// Download ESP32 cores and tools through Espressif's China mirror.
    #[serde(default = "default_true")]
    pub use_china_mirror: bool,
}

fn default_true() -> bool {
    true
}

impl Default for Config {
    fn default() -> Self {
        Self {
            board: "esp32:esp32:esp32".to_owned(),
            port: String::new(),
            baud: 115_200,
            sketch: default_sketch_path().to_string_lossy().to_string(),
            cli_path: String::new(),
            font_size: 14.5,
            theme: ThemeChoice::Dark,
            auto_scroll: true,
            use_china_mirror: true,
        }
    }
}

impl Config {
    /// `%APPDATA%\YeIDE`. On the first run after the rename the old
    /// `%APPDATA%\WildIDE` folder is copied over, so settings, the sketch and
    /// the installed Arduino CLI survive the migration.
    pub fn data_dir() -> PathBuf {
        let dir = dirs::data_dir()
            .or_else(dirs::home_dir)
            .unwrap_or_else(|| PathBuf::from("."))
            .join(DATA_DIR_NAME);
        static MIGRATED: OnceLock<()> = OnceLock::new();
        MIGRATED.get_or_init(|| migrate_legacy_dir(&dir));
        dir
    }

    pub fn tools_dir() -> PathBuf {
        Self::data_dir().join("tools")
    }

    /// Stable build directory. Keeping it outside the sketch folder avoids
    /// polluting the user's project and lets `arduino-cli upload --input-dir`
    /// reuse the exact binaries produced by the compile step.
    pub fn build_dir() -> PathBuf {
        Self::data_dir().join("build")
    }

    pub fn config_path() -> PathBuf {
        Self::data_dir().join("config.json")
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        let mut cfg = fs::read_to_string(&path)
            .ok()
            .and_then(|text| serde_json::from_str::<Self>(text.trim_start_matches('\u{feff}')).ok())
            .unwrap_or_default();
        cfg.relocate_legacy_paths();

        if cfg.baud == 0 {
            cfg.baud = 115_200;
        }
        if cfg.font_size < 10.0 || cfg.font_size > 32.0 {
            cfg.font_size = 14.5;
        }
        if cfg.board.trim().is_empty() {
            cfg.board = "esp32:esp32:esp32".to_owned();
        }
        if cfg.sketch.trim().is_empty() {
            cfg.sketch = default_sketch_path().to_string_lossy().to_string();
        }
        cfg
    }

    /// Rewrite paths that still point into the pre-rename data folder:
    /// `config.json` is copied as-is during the migration, so its `sketch` and
    /// `cli_path` entries would otherwise keep referencing `%APPDATA%\WildIDE`.
    fn relocate_legacy_paths(&mut self) {
        let legacy = Self::data_dir().with_file_name(LEGACY_DIR_NAME);
        let new = Self::data_dir();
        self.sketch = replace_dir_prefix(&self.sketch, &legacy, &new);
        self.cli_path = replace_dir_prefix(&self.cli_path, &legacy, &new);
    }

    pub fn save(&self) -> io::Result<()> {
        let path = Self::config_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let text = serde_json::to_string_pretty(self).unwrap_or_default();
        fs::write(path, text)
    }

    pub fn sketch_path(&self) -> PathBuf {
        PathBuf::from(&self.sketch)
    }

    pub fn sketch_dir(&self) -> PathBuf {
        self.sketch_path()
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(Self::data_dir)
    }

    pub fn sketch_name(&self) -> String {
        self.sketch_path()
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_else(|| format!("{DEFAULT_SKETCH_NAME}.ino"))
    }

    /// Make sure the configured sketch exists. Returns true when a new file
    /// was created (the caller should then load the template).
    pub fn ensure_sketch(&self) -> io::Result<bool> {
        let path = self.sketch_path();
        if path.exists() {
            return Ok(false);
        }
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(path, DEFAULT_CODE)?;
        Ok(true)
    }
}

pub fn default_sketch_path() -> PathBuf {
    Config::data_dir()
        .join("sketch")
        .join(DEFAULT_SKETCH_NAME)
        .join(format!("{DEFAULT_SKETCH_NAME}.ino"))
}

/// Copy the pre-rename `WildIDE` folder next to `new_dir`, but only when
/// `new_dir` does not exist yet, so an already migrated (or fresh) install is
/// never overwritten. Best effort: a failed copy just falls back to defaults.
fn migrate_legacy_dir(new_dir: &Path) {
    let legacy = new_dir.with_file_name(LEGACY_DIR_NAME);
    if new_dir.exists() || !legacy.exists() {
        return;
    }
    copy_dir_all(&legacy, new_dir);
}

/// Recursively copy `from` into `to`; individual failures are ignored.
fn copy_dir_all(from: &Path, to: &Path) {
    let Ok(entries) = fs::read_dir(from) else {
        return;
    };
    if fs::create_dir_all(to).is_err() {
        return;
    }
    for entry in entries.flatten() {
        let src = entry.path();
        let dst = to.join(entry.file_name());
        match entry.file_type() {
            Ok(kind) if kind.is_dir() => copy_dir_all(&src, &dst),
            Ok(_) => {
                let _ = fs::copy(&src, &dst);
            }
            Err(_) => {}
        }
    }
}

/// Replace the leading `from` directory with `to`, ignoring case (Windows
/// paths) and requiring a path-segment boundary. Anything else is untouched.
fn replace_dir_prefix(text: &str, from: &Path, to: &Path) -> String {
    let (Some(from), Some(to)) = (from.to_str(), to.to_str()) else {
        return text.to_owned();
    };
    if text.len() < from.len() || !text.is_char_boundary(from.len()) {
        return text.to_owned();
    }
    let (prefix, rest) = text.split_at(from.len());
    if prefix.eq_ignore_ascii_case(from)
        && (rest.is_empty() || rest.starts_with('\\') || rest.starts_with('/'))
    {
        format!("{to}{rest}")
    } else {
        text.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_is_usable() {
        let cfg = Config::default();
        assert_eq!(cfg.board, "esp32:esp32:esp32");
        assert_eq!(cfg.baud, 115_200);
        assert!(cfg.sketch.ends_with("YeSketch.ino"));
        assert!(cfg.font_size >= 10.0);
        assert!(cfg.use_china_mirror);
    }

    #[test]
    fn config_roundtrips() {
        let cfg = Config::default();
        let text = serde_json::to_string(&cfg).unwrap();
        let back: Config = serde_json::from_str(&text).unwrap();
        assert_eq!(back.board, cfg.board);
        assert_eq!(back.sketch, cfg.sketch);
        assert_eq!(back.use_china_mirror, cfg.use_china_mirror);
    }

    #[test]
    fn old_config_enables_china_mirror_by_default() {
        let back: Config = serde_json::from_str(r#"{"board":"esp32:esp32:esp32"}"#).unwrap();
        assert!(back.use_china_mirror);
        assert_eq!(back.baud, 115_200);
    }

    #[test]
    fn config_loader_tolerates_utf8_bom() {
        let text = "\u{feff}{\"board\":\"esp32:esp32:lolin_s2_mini\"}";
        let cfg: Config =
            serde_json::from_str(text.trim_start_matches('\u{feff}')).expect("BOM-free JSON");
        assert_eq!(cfg.board, "esp32:esp32:lolin_s2_mini");
    }

    #[test]
    fn build_dir_lives_under_app_data() {
        assert!(Config::build_dir().ends_with("YeIDE/build"));
    }

    #[test]
    fn legacy_data_dir_is_copied_once() {
        let root = std::env::temp_dir().join(format!("ye-ide-migrate-{}", std::process::id()));
        let legacy = root.join(LEGACY_DIR_NAME);
        let new = root.join(DATA_DIR_NAME);
        let _ = fs::remove_dir_all(&root);

        fs::create_dir_all(legacy.join("sketch")).unwrap();
        fs::write(legacy.join("config.json"), "{}").unwrap();
        fs::write(legacy.join("sketch").join("old.ino"), "code").unwrap();

        migrate_legacy_dir(&new);
        assert_eq!(fs::read_to_string(new.join("config.json")).unwrap(), "{}");
        assert_eq!(
            fs::read_to_string(new.join("sketch").join("old.ino")).unwrap(),
            "code"
        );

        // An existing new directory is never overwritten.
        fs::write(new.join("config.json"), "keep").unwrap();
        migrate_legacy_dir(&new);
        assert_eq!(fs::read_to_string(new.join("config.json")).unwrap(), "keep");

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn legacy_paths_are_relocated_to_the_new_dir() {
        let legacy = PathBuf::from(r"C:\Users\me\AppData\Roaming\WildIDE");
        let new = PathBuf::from(r"C:\Users\me\AppData\Roaming\YeIDE");
        assert_eq!(
            replace_dir_prefix(
                r"C:\Users\me\AppData\Roaming\WildIDE\sketch\a.ino",
                &legacy,
                &new
            ),
            r"C:\Users\me\AppData\Roaming\YeIDE\sketch\a.ino"
        );
        // Unrelated paths stay untouched.
        let other = r"D:\projects\WildIDE\sketch\a.ino";
        assert_eq!(replace_dir_prefix(other, &legacy, &new), other);
        // Neither does a directory that merely shares the name as a prefix.
        let sibling = r"C:\Users\me\AppData\Roaming\WildIDE2\a.ino";
        assert_eq!(replace_dir_prefix(sibling, &legacy, &new), sibling);
    }
}
