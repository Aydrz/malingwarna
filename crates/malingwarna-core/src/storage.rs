use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use uuid::Uuid;

use crate::cube::{cube_row_count, render_cube_lut};
use crate::image_io::{render_comparison_strip_png, ComparisonPanel};
use crate::model::{
    generate_xmp_uuid, is_valid_xmp_uuid, AppSettings, AppStateSummary, CoreError, ExportRequest,
    ExportResult, HistoryEntry, InstallResult, PresetRecipe, DEFAULT_PRESET_GROUP,
    DEFAULT_PRESET_NAME,
};
use crate::xmp::render_xmp;

pub const MAX_HISTORY_ITEMS: usize = 20;

const RESERVED_WINDOWS_NAMES: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

pub fn utc_now_iso8601() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let days = (secs / 86_400) as i64;
    let day_secs = secs % 86_400;
    let hour = day_secs / 3600;
    let minute = (day_secs % 3600) / 60;
    let second = day_secs % 60;

    // Howard Hinnant's civil_from_days algorithm (Gregorian calendar)
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if month <= 2 { y + 1 } else { y };

    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}

pub fn sanitize_filename(raw: &str, fallback: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut prev_space = false;
    for ch in raw.chars() {
        if ch.is_control() || matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') {
            if !prev_space {
                out.push('_');
                prev_space = true;
            }
        } else if ch.is_whitespace() {
            if !prev_space {
                out.push(' ');
                prev_space = true;
            }
        } else {
            out.push(ch);
            prev_space = false;
        }
    }

    let trimmed = out
        .trim_matches(|c: char| c.is_whitespace() || c == '.' || c == '_')
        .to_string();
    if trimmed.is_empty() {
        return fallback.to_string();
    }
    let upper = trimmed.to_ascii_uppercase();
    if RESERVED_WINDOWS_NAMES.contains(&upper.as_str()) {
        return format!("{trimmed}_preset");
    }
    trimmed
}

/// Writes via a sibling `*.malingwarna.tmp` file, syncs, closes, then renames; removes temp file on error.
pub fn atomic_write_bytes(target_path: &Path, bytes: &[u8]) -> Result<(), CoreError> {
    let parent = target_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent).map_err(|source| CoreError::Io {
        path: parent.display().to_string(),
        source,
    })?;

    let base_name = target_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("output");
    let nonce = &Uuid::new_v4().simple().to_string()[..8];
    let tmp_path = parent.join(format!("{base_name}.{nonce}.malingwarna.tmp"));

    let write_res = (|| -> Result<(), std::io::Error> {
        let mut file = File::create(&tmp_path)?;
        file.write_all(bytes)?;
        file.flush()?;
        file.sync_all()?;
        Ok(())
    })();

    if let Err(source) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(CoreError::Io {
            path: tmp_path.display().to_string(),
            source,
        });
    }

    if let Err(source) = fs::rename(&tmp_path, target_path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(CoreError::Io {
            path: target_path.display().to_string(),
            source,
        });
    }

    Ok(())
}

pub fn atomic_write_str(target_path: &Path, content: &str) -> Result<(), CoreError> {
    atomic_write_bytes(target_path, content.as_bytes())
}

fn roaming_appdata_root() -> Result<PathBuf, CoreError> {
    if let Ok(val) = std::env::var("APPDATA") {
        if !val.trim().is_empty() {
            return Ok(PathBuf::from(val));
        }
    }
    if let Ok(profile) = std::env::var("USERPROFILE") {
        if !profile.trim().is_empty() {
            return Ok(PathBuf::from(profile).join("AppData").join("Roaming"));
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        if !home.trim().is_empty() {
            return Ok(PathBuf::from(home).join(".config"));
        }
    }
    Err(CoreError::StorageDirUnavailable(
        "Neither APPDATA nor USERPROFILE environment variables are set.".to_string(),
    ))
}

pub fn app_data_dir() -> Result<PathBuf, CoreError> {
    Ok(roaming_appdata_root()?.join("MalingWarna"))
}

pub fn lightroom_settings_root() -> Result<PathBuf, CoreError> {
    Ok(roaming_appdata_root()?
        .join("Adobe")
        .join("CameraRaw")
        .join("Settings"))
}

pub fn load_settings_in(app_dir: &Path) -> Result<AppSettings, CoreError> {
    let path = app_dir.join("settings.json");
    if !path.exists() {
        return Ok(AppSettings::default());
    }
    let raw = fs::read_to_string(&path).map_err(|source| CoreError::Io {
        path: path.display().to_string(),
        source,
    })?;
    serde_json::from_str(&raw).map_err(|e| CoreError::Serialization(e.to_string()))
}

pub fn save_settings_in(app_dir: &Path, settings: &AppSettings) -> Result<(), CoreError> {
    let path = app_dir.join("settings.json");
    let mut json =
        serde_json::to_string_pretty(settings).map_err(|e| CoreError::Serialization(e.to_string()))?;
    json.push('\n');
    atomic_write_str(&path, &json)
}

pub fn load_settings() -> Result<AppSettings, CoreError> {
    let dir = app_data_dir()?;
    load_settings_in(&dir)
}

pub fn save_settings(settings: &AppSettings) -> Result<(), CoreError> {
    let dir = app_data_dir()?;
    save_settings_in(&dir, settings)
}

pub fn load_history_in(app_dir: &Path) -> Result<Vec<HistoryEntry>, CoreError> {
    let path = app_dir.join("history.json");
    if !path.exists() {
        return Ok(Vec::new());
    }
    let raw = fs::read_to_string(&path).map_err(|source| CoreError::Io {
        path: path.display().to_string(),
        source,
    })?;
    let mut items: Vec<HistoryEntry> =
        serde_json::from_str(&raw).map_err(|e| CoreError::Serialization(e.to_string()))?;
    items.truncate(MAX_HISTORY_ITEMS);
    Ok(items)
}

pub fn push_history_entry_in(
    app_dir: &Path,
    entry: HistoryEntry,
) -> Result<Vec<HistoryEntry>, CoreError> {
    let mut items = load_history_in(app_dir).unwrap_or_default();
    items.retain(|existing| existing.id != entry.id);
    items.insert(0, entry);
    items.truncate(MAX_HISTORY_ITEMS);

    let path = app_dir.join("history.json");
    let mut json =
        serde_json::to_string_pretty(&items).map_err(|e| CoreError::Serialization(e.to_string()))?;
    json.push('\n');
    atomic_write_str(&path, &json)?;
    Ok(items)
}

pub fn load_history() -> Result<Vec<HistoryEntry>, CoreError> {
    let dir = app_data_dir()?;
    load_history_in(&dir)
}

pub fn push_history_entry(entry: HistoryEntry) -> Result<Vec<HistoryEntry>, CoreError> {
    let dir = app_data_dir()?;
    push_history_entry_in(&dir, entry)
}

pub fn load_app_state_summary_in(
    app_dir: &Path,
    lr_root: Option<&Path>,
) -> Result<AppStateSummary, CoreError> {
    let settings = load_settings_in(app_dir)?;
    let history = load_history_in(app_dir).unwrap_or_default();
    let (lightroom_dir, lightroom_detected) = match lr_root {
        Some(p) => (Some(p.display().to_string()), p.is_dir()),
        None => (None, false),
    };
    Ok(AppStateSummary {
        settings,
        history,
        lightroom_dir,
        lightroom_detected,
    })
}

pub fn load_app_state_summary() -> Result<AppStateSummary, CoreError> {
    let app_dir = app_data_dir()?;
    let lr_root = lightroom_settings_root().ok();
    load_app_state_summary_in(&app_dir, lr_root.as_deref())
}

pub fn save_recipe_json(path: &Path, recipe: &PresetRecipe) -> Result<(), CoreError> {
    let mut json =
        serde_json::to_string_pretty(recipe).map_err(|e| CoreError::Serialization(e.to_string()))?;
    json.push('\n');
    atomic_write_str(path, &json)
}

/// Loads canonical `PresetRecipe` JSON or legacy Node CLI `{ "recipe": ... }` files.
pub fn load_recipe_json(path: &Path) -> Result<PresetRecipe, CoreError> {
    if !path.exists() {
        return Err(CoreError::FileNotFound(path.display().to_string()));
    }
    let raw = fs::read_to_string(path).map_err(|source| CoreError::Io {
        path: path.display().to_string(),
        source,
    })?;
    let mut val: serde_json::Value =
        serde_json::from_str(&raw).map_err(|e| CoreError::Serialization(e.to_string()))?;

    let mut recipe_val = if let Some(inner) = val.get_mut("recipe") {
        inner.take()
    } else {
        val
    };

    // Migrate legacy CLI fields (basic.texture/clarity/dehaze/vibrance/saturation -> presence.*)
    if let Some(obj) = recipe_val.as_object_mut() {
        let missing_presence = obj.get("presence").is_none_or(|p| p.is_null());
        if missing_presence {
            if let Some(basic) = obj.get("basic").and_then(|b| b.as_object()) {
                let mut presence = serde_json::Map::new();
                for key in ["texture", "clarity", "dehaze", "vibrance", "saturation"] {
                    if let Some(v) = basic.get(key) {
                        presence.insert(key.to_string(), v.clone());
                    }
                }
                if !presence.is_empty() {
                    obj.insert("presence".to_string(), serde_json::Value::Object(presence));
                }
            }
        }
    }

    let mut recipe: PresetRecipe =
        serde_json::from_value(recipe_val).map_err(|e| CoreError::Serialization(e.to_string()))?;
    if !is_valid_xmp_uuid(&recipe.uuid) {
        recipe.uuid = generate_xmp_uuid();
    }
    Ok(recipe)
}

pub fn install_xmp_to_dir(
    settings_root: &Path,
    recipe: &PresetRecipe,
) -> Result<InstallResult, CoreError> {
    let lightroom_dir_existed = settings_root.is_dir();
    let group_dir = sanitize_filename(&recipe.group, DEFAULT_PRESET_GROUP);
    let file_stem = sanitize_filename(&recipe.name, DEFAULT_PRESET_NAME);
    let dest_path = settings_root.join(group_dir).join(format!("{file_stem}.xmp"));

    let xmp_xml = render_xmp(recipe);
    atomic_write_str(&dest_path, &xmp_xml)?;

    Ok(InstallResult {
        installed_path: dest_path.display().to_string(),
        lightroom_settings_dir: settings_root.display().to_string(),
        lightroom_dir_existed,
    })
}

pub fn install_xmp_to_lightroom(recipe: &PresetRecipe) -> Result<InstallResult, CoreError> {
    let root = lightroom_settings_root()?;
    install_xmp_to_dir(&root, recipe)
}

pub fn export_preset_files(
    recipe: &PresetRecipe,
    req: &ExportRequest,
    strip_panels: Option<&[ComparisonPanel<'_>]>,
) -> Result<ExportResult, CoreError> {
    if !req.export_xmp && !req.export_cube && !req.export_preview_strip {
        return Err(CoreError::InvalidInput(
            "Select at least one export format (.xmp, .cube, or comparison PNG).".to_string(),
        ));
    }

    let expected_cube_rows = if req.export_cube {
        Some(cube_row_count(req.cube_size)?)
    } else {
        None
    };

    if req.export_preview_strip {
        match strip_panels {
            Some(panels) if !panels.is_empty() => {}
            _ => {
                return Err(CoreError::InvalidInput(
                    "Comparison strip export requires at least one decoded image panel.".to_string(),
                ));
            }
        }
    }

    let raw_stem = req
        .file_stem
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(&recipe.name);
    let stem = sanitize_filename(raw_stem, DEFAULT_PRESET_NAME);
    let out_dir = PathBuf::from(req.output_dir.trim());

    let resolve_target = |override_path: &Option<String>, ext: &str| -> Result<PathBuf, CoreError> {
        if let Some(p) = override_path.as_deref().filter(|s| !s.trim().is_empty()) {
            return Ok(PathBuf::from(p));
        }
        if req.output_dir.trim().is_empty() {
            return Err(CoreError::InvalidInput(
                "Output directory is required when explicit file paths are not provided."
                    .to_string(),
            ));
        }
        Ok(out_dir.join(format!("{stem}.{ext}")))
    };

    let xmp_target = if req.export_xmp {
        Some(resolve_target(&req.xmp_path, "xmp")?)
    } else {
        None
    };
    let cube_target = if req.export_cube {
        Some(resolve_target(&req.cube_path, "cube")?)
    } else {
        None
    };
    let strip_target = if req.export_preview_strip {
        let target = if let Some(p) = req
            .preview_strip_path
            .as_deref()
            .filter(|s| !s.trim().is_empty())
        {
            PathBuf::from(p)
        } else {
            if req.output_dir.trim().is_empty() {
                return Err(CoreError::InvalidInput(
                    "Output directory is required for comparison strip export.".to_string(),
                ));
            }
            out_dir.join(format!("{stem}_compare.png"))
        };
        Some(target)
    } else {
        None
    };

    // Render all payloads before writing so validation failures leave no partial files.
    let xmp_text = xmp_target.as_ref().map(|_| render_xmp(recipe));
    let cube_text = match cube_target {
        Some(_) => Some(render_cube_lut(recipe, req.cube_size)?),
        None => None,
    };
    let strip_png = match (strip_target.as_ref(), strip_panels) {
        (Some(_), Some(panels)) => Some(render_comparison_strip_png(panels)?),
        _ => None,
    };

    let mut result = ExportResult {
        xmp_path: None,
        cube_path: None,
        preview_strip_path: None,
        cube_rows: None,
    };

    if let (Some(path), Some(text)) = (xmp_target, xmp_text) {
        atomic_write_str(&path, &text)?;
        result.xmp_path = Some(path.display().to_string());
    }
    if let (Some(path), Some(text)) = (cube_target, cube_text) {
        atomic_write_str(&path, &text)?;
        result.cube_path = Some(path.display().to_string());
        result.cube_rows = expected_cube_rows;
    }
    if let (Some(path), Some(png_bytes)) = (strip_target, strip_png) {
        atomic_write_bytes(&path, &png_bytes)?;
        result.preview_strip_path = Some(path.display().to_string());
    }

    Ok(result)
}
