use std::path::Path;

/// Replace a cache only after the complete JSON has been serialized and flushed.
pub fn save_json_atomic(path: &Path, value: &impl serde::Serialize) -> anyhow::Result<()> {
    let parent = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    std::fs::create_dir_all(parent)?;
    let mut file = tempfile::NamedTempFile::new_in(parent)?;
    serde_json::to_writer_pretty(file.as_file_mut(), value)?;
    file.as_file().sync_all()?;
    file.persist(path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replaces_json_and_preserves_old_cache_on_serialization_failure() {
        struct Invalid;
        impl serde::Serialize for Invalid {
            fn serialize<S: serde::Serializer>(&self, _: S) -> Result<S::Ok, S::Error> {
                Err(serde::ser::Error::custom("deliberate serialization failure"))
            }
        }
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nested/cache.json");
        save_json_atomic(&path, &serde_json::json!({"version": 1})).unwrap();
        save_json_atomic(&path, &serde_json::json!({"version": 2})).unwrap();
        let old = std::fs::read(&path).unwrap();
        assert!(save_json_atomic(&path, &Invalid).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), old);
        assert_eq!(std::fs::read_dir(path.parent().unwrap()).unwrap().count(), 1);
        let json: serde_json::Value = serde_json::from_slice(&old).unwrap();
        assert_eq!(json["version"], 2);
    }

    #[test]
    fn reports_unwritable_destination_without_destroying_it() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("existing-directory");
        std::fs::create_dir(&path).unwrap();
        assert!(save_json_atomic(&path, &42).is_err());
        assert!(path.is_dir());
    }
}
