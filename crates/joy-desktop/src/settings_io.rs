//! Same-directory replacement with a rolling recovery copy.
use std::{fs, io::Write, path::Path};

fn replace(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let directory = path.parent().ok_or("Missing settings directory")?;
    let mut temp = tempfile::NamedTempFile::new_in(directory).map_err(|e| e.to_string())?;
    temp.write_all(bytes)
        .and_then(|_| temp.as_file().sync_all())
        .map_err(|e| e.to_string())?;
    temp.persist(path).map_err(|e| e.error.to_string())?;
    Ok(())
}

pub fn replace_with_backup(
    path: &Path,
    bytes: &[u8],
    validate: impl Fn(&[u8]) -> Result<(), String>,
) -> Result<(), String> {
    if bytes.len() as u64 > joy_core::config_tools::MAX_BYTES {
        return Err("Settings exceed 16 MiB".into());
    }
    validate(bytes)?;
    let directory = path.parent().ok_or("Missing settings directory")?;
    fs::create_dir_all(directory).map_err(|e| e.to_string())?;
    // A malformed current file must not replace a usable recovery copy.
    // Use the same bounded reader as offline migration.
    if path.try_exists().map_err(|e| e.to_string())? == true {
        let old = joy_core::config_tools::read(path)?;
        validate(&old).map_err(|e| format!("Existing settings are invalid. Close Portable Joy and move the damaged file before saving: {e}"))?;
        if old == bytes {
            return Ok(());
        }
        let name = path.file_name().ok_or("Invalid settings path")?;
        let mut backup_name = name.to_os_string();
        backup_name.push(".previous");
        // Do not overwrite the settings if their previous bytes cannot be saved.
        replace(&directory.join(backup_name), &old)?;
    }
    replace(path, bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preserves_previous_bytes_and_ignores_unchanged_save() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        replace_with_backup(&path, b"old invalid data", |_| Ok(())).unwrap();
        replace_with_backup(&path, b"{}", |_| Ok(())).unwrap();
        replace_with_backup(&path, b"{}", |_| Ok(())).unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"{}");
        assert_eq!(
            fs::read(dir.path().join("config.json.previous")).unwrap(),
            b"old invalid data"
        );
    }
    #[test]
    fn damaged_current_file_preserves_valid_backup() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        let backup = dir.path().join("config.json.previous");
        fs::write(&path, b"damaged").unwrap();
        fs::write(&backup, b"{}").unwrap();
        let validate = |bytes: &[u8]| {
            serde_json::from_slice::<serde_json::Value>(bytes)
                .map(|_| ())
                .map_err(|e| e.to_string())
        };
        assert!(replace_with_backup(&path, b"{\"new\":true}", validate).is_err());
        assert_eq!(fs::read(path).unwrap(), b"damaged");
        assert_eq!(fs::read(backup).unwrap(), b"{}");
    }
    #[test]
    fn failed_backup_preserves_original() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        fs::write(&path, b"old").unwrap();
        fs::create_dir(dir.path().join("config.json.previous")).unwrap();
        assert!(replace_with_backup(&path, b"new", |_| Ok(())).is_err());
        assert_eq!(fs::read(path).unwrap(), b"old");
    }
}
