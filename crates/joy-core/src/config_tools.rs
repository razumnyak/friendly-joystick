//! Offline configuration validation and migration. Never changes installed settings.
use crate::{Config, ImportReport, LegacyConfig};
use serde::Serialize;
use serde_json::{Value, json};
use std::{
    fs,
    io::{Read, Write},
    path::Path,
};

pub const MAX_BYTES: u64 = 16 * 1024 * 1024;

#[derive(Debug, Serialize)]
pub struct Migration {
    pub source_format: &'static str,
    pub config: Config,
    pub legacy: Option<ImportReport>,
}

pub fn parse(bytes: &[u8]) -> Result<Migration, String> {
    if bytes.len() as u64 > MAX_BYTES {
        return Err("Configuration exceeds 16 MiB".into());
    }
    let text = std::str::from_utf8(bytes).map_err(|e| e.to_string())?;
    let text = text.trim_start_matches('\u{feff}');
    let value: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let object = value.as_object().ok_or("Expected a configuration object")?;
    if object.contains_key("version") || object.contains_key("profiles") {
        let config = parse_modern(bytes)?;
        return Ok(Migration {
            source_format: "rust",
            config,
            legacy: None,
        });
    }
    // An empty object is ambiguous. The GUI's explicit legacy import can still accept it.
    if object.is_empty() {
        return Err(
            "Empty configuration: select a recognized binds.json or Rust config.json".into(),
        );
    }
    let mut config = Config::default();
    let report = LegacyConfig::parse(text)?.apply(&mut config)?;
    Ok(Migration {
        source_format: "legacy",
        config,
        legacy: Some(report),
    })
}

/// Read only the current Rust schema. Legacy files require explicit import.
pub fn parse_modern(bytes: &[u8]) -> Result<Config, String> {
    if bytes.len() as u64 > MAX_BYTES {
        return Err("Configuration exceeds 16 MiB".into());
    }
    let text = std::str::from_utf8(bytes).map_err(|e| e.to_string())?;
    let config: Config =
        serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| e.to_string())?;
    config.validate()?;
    Ok(config)
}

pub fn read(path: &Path) -> Result<Vec<u8>, String> {
    let mut file = fs::File::open(path).map_err(|e| e.to_string())?;
    if !file.metadata().map_err(|e| e.to_string())?.is_file() {
        return Err("Expected a regular file".into());
    }
    let mut bytes = Vec::new();
    Read::by_ref(&mut file)
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err("Configuration exceeds 16 MiB".into());
    }
    Ok(bytes)
}

pub fn write_new(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| format!("Cannot create {}: {e}", path.display()))?;
    let result = file.write_all(bytes).and_then(|_| file.sync_all());
    drop(file);
    if let Err(e) = result {
        let _ = fs::remove_file(path);
        return Err(e.to_string());
    }
    Ok(())
}

fn pretty(value: &impl Serialize) -> Result<Vec<u8>, String> {
    serde_json::to_vec_pretty(value).map_err(|e| e.to_string())
}

/// Produce a new review directory. Keep the source bytes and never replace installed settings.
pub fn migrate(source: &Path, destination: &Path) -> Result<(), String> {
    migrate_impl(source, destination, false)
}

/// Prepare a validated recovery copy. Do not modify installed settings.
pub fn recover(source: &Path, destination: &Path) -> Result<(), String> {
    migrate_impl(source, destination, true)
}

fn migrate_impl(source: &Path, destination: &Path, modern_only: bool) -> Result<(), String> {
    let original = read(source)?;
    let migration = parse(&original)?;
    if modern_only && migration.source_format != "rust" {
        return Err("Recovery requires a valid Rust config.json or config.json.previous".into());
    }
    let config = pretty(&migration.config)?;
    if config.len() as u64 > MAX_BYTES {
        return Err("Migrated configuration exceeds 16 MiB".into());
    }
    let preferences = migration.legacy.as_ref().map(|r| pretty(&json!({
        "overlay": r.overlay.enabled, "absolute": r.overlay.position, "scale": r.overlay.scale,
        "corner": 1, "margin_x": 20, "margin_y": 20,
    }))).transpose()?;
    let report = pretty(&json!({
        "source_format": migration.source_format,
        "schema_version": migration.config.version,
        "legacy": migration.legacy,
        "notes": ["Review the output before importing. Original bytes are in original.json.",
                   "Legacy fields that the importer does not support remain in original.json. Review migration warnings.",
                   "Modern preferences are stored separately and are not migrated by this command."],
    }))?;
    fs::create_dir(destination).map_err(|e| e.to_string())?;
    let result = (|| {
        write_new(&destination.join("original.json"), &original)?;
        write_new(&destination.join("config.json"), &config)?;
        if let Some(bytes) = preferences {
            write_new(&destination.join("preferences.json"), &bytes)?;
        }
        write_new(&destination.join("migration-report.json"), &report)
    })();
    // Do not remove files that another process may have placed in the new directory.
    if let Err(e) = result {
        return Err(format!("Migration incomplete in the new directory: {e}"));
    }
    Ok(())
}
