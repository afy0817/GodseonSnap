use crate::audio::AudioMode;
use crate::ffmpeg::RecordingFormat;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum LanguagePreference {
    #[default]
    Auto,
    Ko,
    En,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum ImageFormatSetting {
    #[default]
    Png,
    Jpeg,
    Webp,
}

impl ImageFormatSetting {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpg",
            Self::Webp => "webp",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct ShortcutConfig {
    pub region: String,
    pub window: String,
    pub fullscreen: String,
    pub delayed: String,
    pub last_region: String,
    pub record_region: String,
    pub record_fullscreen: String,
    pub record_window: String,
    pub record_stop: String,
}

impl ShortcutConfig {
    pub fn with_modifier_prefix(prefix: &str) -> Self {
        Self {
            region: format!("{prefix}+1"),
            window: format!("{prefix}+2"),
            fullscreen: format!("{prefix}+3"),
            delayed: format!("{prefix}+4"),
            last_region: format!("{prefix}+R"),
            record_region: format!("{prefix}+5"),
            record_fullscreen: format!("{prefix}+6"),
            record_window: format!("{prefix}+7"),
            record_stop: format!("{prefix}+S"),
        }
    }
}

impl Default for ShortcutConfig {
    fn default() -> Self {
        if cfg!(target_os = "macos") {
            Self::with_modifier_prefix("Command+Shift")
        } else {
            Self::with_modifier_prefix("Alt+Shift")
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SavedRegion {
    pub monitor_id: u32,
    pub pixel_x: u32,
    pub pixel_y: u32,
    pub pixel_width: u32,
    pub pixel_height: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub copy_after_capture: bool,
    pub save_after_capture: bool,
    pub open_editor_after_capture: bool,
    pub include_window_shadow: bool,
    pub delay_seconds: u32,
    pub shortcuts: ShortcutConfig,
    pub last_region: Option<SavedRegion>,
    pub default_save_dir: Option<String>,
    pub filename_template: String,
    pub default_save_format: ImageFormatSetting,
    pub jpeg_quality: u8,
    pub save_sequence: u64,
    pub ffmpeg_path: Option<String>,
    pub recording_format: RecordingFormat,
    pub recording_fps: u32,
    pub recording_gif_fps: u32,
    pub recording_audio_mode: AudioMode,
    pub recording_mic_device: Option<String>,
    pub recording_show_cursor: bool,
    pub language: LanguagePreference,
    pub check_updates_on_start: bool,
    pub skipped_update_version: Option<String>,
}

pub const DEFAULT_FILENAME_TEMPLATE: &str = "GodseonSnap_{date}_{time}_{ms}";
const LEGACY_DEFAULT_FILENAME_TEMPLATE: &str = "GodseonSnap_{date}_{time}_{app}_{seq}";

impl Default for Settings {
    fn default() -> Self {
        Self {
            copy_after_capture: true,
            save_after_capture: false,
            open_editor_after_capture: true,
            include_window_shadow: true,
            delay_seconds: 3,
            shortcuts: ShortcutConfig::default(),
            last_region: None,
            default_save_dir: None,
            filename_template: DEFAULT_FILENAME_TEMPLATE.to_string(),
            default_save_format: ImageFormatSetting::Png,
            jpeg_quality: 90,
            save_sequence: 1,
            ffmpeg_path: None,
            recording_format: RecordingFormat::Mp4,
            recording_fps: 30,
            recording_gif_fps: 15,
            recording_audio_mode: AudioMode::None,
            recording_mic_device: None,
            recording_show_cursor: true,
            language: LanguagePreference::Auto,
            check_updates_on_start: true,
            skipped_update_version: None,
        }
    }
}

pub fn settings_path(config_dir: &Path) -> PathBuf {
    config_dir.join("settings.json")
}

pub fn load_settings(config_dir: &Path) -> Result<Settings, String> {
    let path = settings_path(config_dir);
    if !path.exists() {
        return Ok(Settings::default());
    }
    let content = fs::read_to_string(&path)
        .map_err(|err| format!("Failed to read settings file {}: {err}", path.display()))?;
    let mut parsed: Settings = serde_json::from_str(&content)
        .map_err(|err| format!("Failed to parse settings file {}: {err}", path.display()))?;
    normalize_settings(&mut parsed);
    let mut migrated = false;
    if parsed.filename_template == LEGACY_DEFAULT_FILENAME_TEMPLATE {
        parsed.filename_template = DEFAULT_FILENAME_TEMPLATE.to_string();
        migrated = true;
    }
    #[cfg(target_os = "macos")]
    if parsed.shortcuts == ShortcutConfig::with_modifier_prefix("Alt+Shift") {
        parsed.shortcuts = ShortcutConfig::default();
        migrated = true;
    }
    if migrated {
        let _ = save_settings(config_dir, &parsed);
    }
    Ok(parsed)
}

pub fn save_settings(config_dir: &Path, settings: &Settings) -> Result<(), String> {
    fs::create_dir_all(config_dir).map_err(|err| {
        format!(
            "Failed to create config directory {}: {err}",
            config_dir.display()
        )
    })?;
    let path = settings_path(config_dir);
    let tmp_path = config_dir.join("settings.json.tmp");
    let json = serde_json::to_string_pretty(settings)
        .map_err(|err| format!("Failed to serialize settings: {err}"))?;
    fs::write(&tmp_path, json)
        .map_err(|err| format!("Failed to write temp settings {}: {err}", tmp_path.display()))?;
    let attempts = if cfg!(target_os = "windows") { 4 } else { 1 };
    let mut last_err = None;
    for attempt in 0..attempts {
        match fs::rename(&tmp_path, &path) {
            Ok(()) => return Ok(()),
            Err(err) => {
                last_err = Some(err);
                if attempt + 1 < attempts {
                    std::thread::sleep(std::time::Duration::from_millis(20));
                }
            }
        }
    }
    Err(format!(
        "Failed to replace settings {}: {}",
        path.display(),
        last_err.expect("rename failed without error")
    ))
}

pub fn normalize_delay_seconds(seconds: u32) -> u32 {
    match seconds {
        3 | 5 | 10 => seconds,
        _ => 3,
    }
}

pub fn normalize_settings(settings: &mut Settings) {
    settings.delay_seconds = normalize_delay_seconds(settings.delay_seconds);
    settings.jpeg_quality = settings.jpeg_quality.clamp(1, 100);
    if settings.filename_template.trim().is_empty() {
        settings.filename_template = Settings::default().filename_template;
    }
    if settings.save_sequence == 0 {
        settings.save_sequence = 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn unique_temp_dir(prefix: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system time before unix epoch")
            .as_nanos();
        std::env::temp_dir().join(format!("godseon-snap-{prefix}-{nanos}"))
    }

    #[test]
    fn settings_roundtrip_and_missing_defaults() {
        let dir = unique_temp_dir("settings");
        let default_loaded = load_settings(&dir).expect("missing file should yield defaults");
        assert_eq!(default_loaded, Settings::default());

        let custom = Settings {
            copy_after_capture: false,
            save_after_capture: true,
            open_editor_after_capture: false,
            include_window_shadow: false,
            delay_seconds: 10,
            shortcuts: ShortcutConfig {
                region: "Alt+Shift+Q".to_string(),
                ..ShortcutConfig::default()
            },
            last_region: Some(SavedRegion {
                monitor_id: 42,
                pixel_x: 10,
                pixel_y: 20,
                pixel_width: 300,
                pixel_height: 200,
            }),
            default_save_dir: Some("/tmp/snaps".to_string()),
            filename_template: "Snap_{date}_{seq}".to_string(),
            default_save_format: ImageFormatSetting::Webp,
            jpeg_quality: 85,
            save_sequence: 12,
            ffmpeg_path: Some("/opt/homebrew/bin/ffmpeg".to_string()),
            recording_format: RecordingFormat::Webm,
            recording_fps: 60,
            recording_gif_fps: 10,
            recording_audio_mode: AudioMode::Mic,
            recording_mic_device: Some("Built-in Mic".to_string()),
            recording_show_cursor: false,
            language: LanguagePreference::En,
            check_updates_on_start: false,
            skipped_update_version: Some("0.2.0".to_string()),
        };
        save_settings(&dir, &custom).expect("save_settings failed");
        let loaded = load_settings(&dir).expect("load_settings failed");
        assert_eq!(loaded, custom);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn legacy_settings_without_post_capture_fields_use_defaults() {
        let legacy_json = r#"{"closeBehavior":"quit","closeAfterCopy":true,"delaySeconds":5}"#;
        let parsed: Settings = serde_json::from_str(legacy_json).expect("legacy json should parse");
        assert_eq!(parsed.delay_seconds, 5);
        assert!(parsed.copy_after_capture);
        assert!(!parsed.save_after_capture);
        assert!(parsed.open_editor_after_capture);
        assert_eq!(parsed.filename_template, DEFAULT_FILENAME_TEMPLATE);
    }

    #[test]
    fn load_settings_migrates_legacy_default_filename_template_only() {
        let dir = unique_temp_dir("filename-template-migration");
        let legacy = Settings {
            filename_template: LEGACY_DEFAULT_FILENAME_TEMPLATE.to_string(),
            ..Settings::default()
        };
        save_settings(&dir, &legacy).expect("save legacy template");
        let migrated = load_settings(&dir).expect("load migrated settings");
        assert_eq!(migrated.filename_template, DEFAULT_FILENAME_TEMPLATE);

        let custom = Settings {
            filename_template: "Custom_{date}_{seq}".to_string(),
            ..Settings::default()
        };
        save_settings(&dir, &custom).expect("save custom template");
        let kept = load_settings(&dir).expect("load custom settings");
        assert_eq!(kept.filename_template, "Custom_{date}_{seq}");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn invalid_delay_falls_back_to_three_seconds() {
        assert_eq!(normalize_delay_seconds(3), 3);
        assert_eq!(normalize_delay_seconds(5), 5);
        assert_eq!(normalize_delay_seconds(10), 10);
        assert_eq!(normalize_delay_seconds(7), 3);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn macos_defaults_use_command_and_migrate_legacy_alt_defaults() {
        assert!(ShortcutConfig::default().region.starts_with("Command+Shift+"));

        let dir = unique_temp_dir("macos-shortcut-migration");
        let legacy = Settings {
            shortcuts: ShortcutConfig::with_modifier_prefix("Alt+Shift"),
            ..Settings::default()
        };
        save_settings(&dir, &legacy).expect("save legacy settings");
        let migrated = load_settings(&dir).expect("load migrated settings");
        assert_eq!(migrated.shortcuts, ShortcutConfig::with_modifier_prefix("Command+Shift"));

        let _ = fs::remove_dir_all(&dir);
    }
}
